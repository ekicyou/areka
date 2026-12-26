# Brief: text-typesetting

> 2026-10-01 `/kiro-discovery`（シェル内バルーン）で起票。roadmap「シェル内バルーン」節。**正典に無い areka 独自の組版**だが、普通のバルーンにも効く。本文の file:line は起票時（main `35209987`）の実測＝着手時に引き直すこと。

## Problem

- **縦書きで台詞を書く作者**（シェル内バルーンの参考ゴースト「窓際のぱすたさん」）: 句読点が列の頭に来る、閉じ括弧が列頭に落ちる、数字が横倒しになる。日本語の組版として読みにくい。
- 正典（ukadoc）には禁則・縦中横の決まりが無い（調査で 0 件）。

## Current State

- 折り返しは 1 字ずつ、または `budoux_newline,1` で文節（`crates/areka-emo-text/src/wrap.rs`・`segment.rs`）。**禁則は無い**。行末のぶら下げは「未実装」（`layout.rs` と `region.rs` の注記）。折り返し基準（`wordwrappoint`＝やわらかい）と絶対上限（`validrect`＝かたい）の二段構えは実装済み＝ぶら下げの継ぎ目はある（裁定: 記憶 areka-wordwrappoint-soft-validrect-hard）。
- **縦中横は無い**。`text_combine_upright`・`text_orientation` は**キーの名前の予約だけ**（`crates/areka-emo-text/src/writing.rs`・「M2 で検討、今は記録のみ」）。
- 縦書きの字の向きは DirectWrite の既定のまま。縦書きの字形の観測点が無い（`emo-text-canon-residue` 項目 11）。
- `layout.rs` 977 行＝**先に分割が要る**。

## Desired Outcome（2026-10-01 開発者確定）

- **禁則**: バルーンのキー `line_break`（CSS `line-break` と同じ値: `anywhere`＝禁則なし／`loose`／`normal`／`strict`）。**既定は `anywhere`**＝SSP と同じ折り返しのまま（互換を崩さない）。シェル内バルーンは `balloon.*`ブレスに 1 行書いて入れる。
- **ぶら下げ**: バルーンのキー `hanging_punctuation,allow-end`（CSS `hanging-punctuation`）。行末の句読点が折り返し基準を超えてぶら下がってよいが、絶対上限（`validrect` の遠辺）は超えない。
- **縦中横**: 台本 `\![text,combine-upright,12]`（指定した文字をまとめて横に並べ 1 字分に収める＝CSS `text-combine-upright: all`）と、バルーンのキー `text_combine_upright,digits 2`（半角数字が 2 桁までなら自動＝CSS Writing Modes Level 4 の `digits`）。既定は `none`。
- **字の向き**: バルーンのキー `text_orientation`（CSS と同じ `mixed`／`upright`／`sideways`）。既定は `mixed`。
- **縦書きの字形の確かめ**: 句読点・括弧・長音符が縦書き用の字形で描かれることを観測する点を作る（`emo-text-canon-residue` 項目 11 を引き取る）。
- areka 独自のキーの名前は既存の `writing_mode` と同じく「CSS のプロパティ名の `-` を `_` にしたもの」で揃える。台本の命令は `\![text,…]` の下に並べる（ルビの `\![text,ruby,…]` と同じ入り口・`\!` は汎用の入れ物 1 本で使う側が名前で選ぶ）。

## Approach

- 禁則は折り返しの判定（`wrap.rs` と layout の折り返し点）に「この字の前／後で切ってよいか」の表を足す。表は JIS X 4051 の行頭禁則・行末禁則の文字類に沿い、`loose`／`normal`／`strict` で範囲を変える（CSS Text Level 3 の定義を参照）。
- 縦中横は、範囲の字を 1 つの配置単位（1 字分の箱）として layout に渡し、描画で横組みの小さな塊として描く。
- 1 字ずつの表示（書記素単位）との関係: 縦中横の塊は 1 つの表示単位として一度に現れる（要件で確かめる）。

## Scope

- **In**: 上の 4 つのキー、`\![text,combine-upright,…]`、縦書きの字形の観測点、`layout.rs` の分割、決定論テスト、`doc/compat-architecture.md` §8 への areka 独自の語の登記、`emo-text-canon-residue` の項目 11・15 の引き取りの記録。
- **Out**: ルビと列の間隔（`text-ruby`）・圏点（将来の `\![text,emphasis,…]`）・左右の寄せと影（`text-align-shadow-canon`）。

## Boundary Candidates

- 折り返しの規則（禁則・ぶら下げ）と、配置単位（縦中横）と、描画（字の向き）の 3 つ。

## Out of Boundary

- 正典の折り返しの意味（`wordwrappoint`・`validrect`）は変えない。既定値のままなら今と同じ結果になること。

## Upstream / Downstream

- **Upstream**: α の完成宣言。
- **Downstream**: `text-ruby`（同じ `layout.rs`・ルビの親文字は禁則の単位をまたがない）。

## Existing Spec Touchpoints

- **Extends**: `emo-text-canon-residue`（項目 11「縦書きの字形の観測点」と項目 15「行末のぶら下げ」を本 spec が引き取る＝同 brief へ追記済み）。
- **Adjacent**: `text-align-shadow-canon`（同じ layout・折り返し）・`balloon-color-emoji`（完了・書記素クラスタの単位）。

## Constraints

- 既定値で今の出力と同じになること（既存の決定論テストが無改変で緑）。
- 1 ファイル 1,000 行。決定論テスト網羅は必達。


## 2026-10-24 追記（`/kiro-discovery`・`emo-text-dwrite-fidelity` の起票で）

- **件: 括弧の詰め（約物の詰め）**: ぱすたさんの縦書き（游ゴシック 20px）で「」→っ」の間が 15px 空く（「」」の枠の下半分の空き＋小書きの「っ」の上の空き）。行の途中の全角の括弧を詰めずに組んだ見え方で、正典にない組版の機能。行頭・括弧の連続・行の途中で括弧を半分に詰めるか（CSS `text-spacing-trim` の `normal`／`trim-start`／`space-all` が参考）を本 spec で決める。
- 起票時の実測: DirectWrite の TextLayout は自分では詰めない（送り幅は全部 20.0）。`IDWriteTypography` で `vchw`・`vhal`・`vpal`・`halt` を当てても括弧の送り幅は 20.0 のまま。詰めるなら areka が送り幅を決め、1 字の計測（`draw_metrics.rs`）と行の TextLayout（`draw_line_store.rs`）の両方に同じに効かせる要がある。
- 開き括弧「「」の墨が枠の上端に描かれる件（本来は下端）は詰めとは別のバグで、`emo-text-dwrite-fidelity` が直す。本 spec の詰めは、その直しの後の位置を前提にする。
- 小書きかな（っ・ょ）の下の空きはフォントの縦書き用の字形どおり（Chromium でも同じ）で、直さない。

## 2026-10-30 追記（`default-balloon-selfmade` の完了の棚卸で）

- **件: 折り返した後の行頭の空白**: 半角の行を折り返すと、次の行の先頭に空白が残る（` brown fox …` のように 1 字下がって始まる）。2026-10-29 の実機で、`areka-balloon` を被せた emo2 とどっとさくらを 100% と 200% で見て気付いた（記録は `.kiro/specs/completed/default-balloon-selfmade/verification/real-machine.md` の振り分け 3）。折り返しの切れ目の空白を次の行へ持ち越すか、切れ目で消すか（CSS の `white-space: normal` は行頭の空白を消す）を本 spec で決める。SSP がどう組むかは測っていない。
- **件: 数字の並びが行をまたいで割れる**: `0123456789` が `0`／`123456789` のように行をまたいで割れ、行の頭に `:` が来る（同じ記録の振り分け 4）。行頭の `:` は本 spec の禁則が持つ（既定は `anywhere`）。数字の並び（と英単語）を 1 つの塊として割らないか、どこでも割るかは本 brief に明記が無く、本 spec で決める。SSP がどう組むかは測っていない。
- どちらも正しい振る舞いが ukadoc で決まらず、SSP の測りと開発者の裁定が要るので、`default-balloon-selfmade` ではその場で直さずここへ足した。

## 2026-12-07 棚卸51の再測定（main 92e740f6）
- **前提の変化**（棚卸㉔の後）: `emo-text-dwrite-fidelity`（開き括弧の位置）・`default-balloon-selfmade` は着地した＝上の 2 つの追記の件の前提は満たす。`\!` の名前の表は `crates/areka-runtime/src/consumer_ledger.rs`（411・テストは兄弟へ出た）と一致の検査 `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs` へ移った（棚卸㉓の `crates/areka/src/emo2_boot/` は古い）。配置の層は棚卸㉔から変わっていない（`layout.rs` の分割は済み＝Scope の「`layout.rs` の分割」は外す・ぶら下げの「未実装」の注記は `layout.rs` 35 行目・`layout_scan.rs` 89 行目）。予約キーは `writing.rs` 53 行目ほかに在る。
- **触るファイル**: emo-text の `layout_scan_glyph.rs`（199）・`layout_scan.rs`（530）・`layout.rs`（626）・`wrap.rs`（177）・`segment.rs`（698）・`region.rs`（468）・`lookahead.rs`（335）・`actor_present.rs`（864）・`actor.rs`（850）・`state.rs`（725）・`writing.rs`（477）・`draw.rs`（481）・`draw_line_store.rs`（279）・`draw_metrics.rs`（644）・`viewbox_draw_render.rs`（627）・`lib.rs`（新しい禁則の表の席）、縦中横が押せる範囲に入るなら `choice.rs`（778）、`crates/areka-parsers/src/balloon/{model 794, parse 251}.rs`、名前の表の 2 本、`doc/compat-architecture.md` §8。新しいキーはバルーン定義ごとの値（`ResolvedBalloonText` の側）に置く。
- **規模**: 20〜26（棚卸㉔の 17〜22 に、追記の 3 件＝括弧の詰め・行頭の空白・数字の並び）。
- **先に要るもの**: 働きの前提は満たす。列の上では先頭でない（文字とバルーンの列で `range-choice-tag` → `link-context-copy` → `balloon-link-hover` → `balloon-font-file` の後・4 本とも未着手）。ぶら下がる未完了＝働きで 1 本（`text-ruby`）、列の順で約 10 本（`talk-fast-forward` から後ろ）。
- **優先度の区分**: A のまま（roadmap「シェル内バルーン」節が開発者の 2026-10-01 の確定を出どころに挙げる）。
- **要件定義のモデル**: Opus に改める（新しい境界・並行や時刻の約束・前例の無い骨組みの分かれ目のどれにも当たらない＝表示の単位は `balloon-color-emoji` の書記素の単位、全文の先読みは `budoux-reveal-reflow` が前例。議題が多いことだけでは Fable にしない）。
- **分割の案**（棚卸㉓から持ち越し）: 前半 `text-typesetting`（禁則・ぶら下げ・行頭の空白・数字の並び・縦書きの字形の観測点＝配置の層・`lookahead.rs`・`actor_present.rs`・`actor.rs`・新しい禁則の表と `lib.rs`・`balloon/{model,parse}.rs`）／後半（仮の名前 `text-combine-upright`＝縦中横・字の向き・括弧の詰め＝`state.rs`・`lookahead.rs`・`layout_scan_glyph.rs`・`writing.rs`・`draw*.rs`・`viewbox_draw_render.rs`・`lib.rs`・`balloon/{model,parse}.rs`・名前の表の 2 本）。
- **議題**（持ち越し）: ⑴ 禁則の表を手で書くか UAX#14 のクレートか（クレートなら依存の追加・手書きを推す） ⑵ 縦中横を自前で描く方式 ⑶ 1 字ずつの折り返し（`budoux_newline` なし）でも全文で禁則を決めるか・全文が無い・食い違ったときの落とし先 ⑷ 押せる範囲の中に縦中横があるときの当たりと下線（`state.rs` の `ChoiceSpan`・`choice.rs` の `glyph_cells`）。禁則の実例に emo2 の初回起動トークの行頭の「‥‥」（UAX #14 の LB22）が使える。
- **見つけた穴・古くなった記述**: コードの穴は無い。本文 Current State の「`layout.rs` 977 行＝先に分割が要る」は済んだ。
- **v0.2.0 の間の割り込み**: 不可（`draw.rs`・`draw_line_store.rs`・`draw_metrics.rs`・`viewbox_draw_render.rs`・`lib.rs` が windows-rs-migration の触る一覧に在り、字の向き・縦中横・括弧の詰めは DirectWrite の新しい呼び出しを要る。名前の表が同じウェーブの `sakura-raise-directive` と重なる。列の先頭でもない）。

## 申し送り（parallel-visual-script より）

- **変わった事実**: 流れの `\s` で字の行き先が替わると、残りの台本の折り返しを組み直し、続きが移った字の後ろに境目（`TextItem::Seam`）を置く。
- **見直しが要る論点**: 改行の無い 1,000 字ほどの字の列で、箱の違う絵を 50 往復すると、折り返しの計算が最大 43 ms かかる（release での測り）。境目の続きを文節の終わりで切れば軽くなる見込み（確かめていない）。折り返しの単位を作り直すとき、境目の続きの読む範囲も合わせて決める。
- **参照先**: `.kiro/specs/completed/parallel-visual-script/` の `design.md` の TextFlow・`tasks.md` の Implementation Notes の 6.2。

## 申し送り（`talk-flow-tags` より・2026-12-24）

- `talk-flow-tags` が先に着地していたら、`\_n` の区間の折り返さない字は、`collect_run` でひと続きを閉じ、禁則の計画に入れない。同じ決まりを `typeset_placement` にも入れる。この spec が先なら、向こうが足す。
- 出どころ: `talk-flow-tags/design.md`「ほかの spec との合わせ方」。
