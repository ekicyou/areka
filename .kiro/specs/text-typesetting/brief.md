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

## 申し送り（parallel-visual-script より）

- **変わった事実**: 流れの `\s` で字の行き先が替わると、残りの台本の折り返しを組み直し、続きが移った字の後ろに境目（`TextItem::Seam`）を置く。
- **見直しが要る論点**: 改行の無い 1,000 字ほどの字の列で、箱の違う絵を 50 往復すると、折り返しの計算が最大 43 ms かかる（release での測り）。境目の続きを文節の終わりで切れば軽くなる見込み（確かめていない）。折り返しの単位を作り直すとき、境目の続きの読む範囲も合わせて決める。
- **参照先**: `.kiro/specs/completed/parallel-visual-script/` の `design.md` の TextFlow・`tasks.md` の Implementation Notes の 6.2。

## 申し送り（`talk-flow-tags` より・2026-12-24）

- `talk-flow-tags` が先に着地していたら、`\_n` の区間の折り返さない字は、`collect_run` でひと続きを閉じ、禁則の計画に入れない。同じ決まりを `typeset_placement` にも入れる。この spec が先なら、向こうが足す。
- 出どころ: `talk-flow-tags/design.md`「ほかの spec との合わせ方」。

## 2026-12-27 棚卸66の再測定（main 67bd7f922）

- 前提の変化: 要件・設計・タスクは `main` に在る（12-23）。設計の後に `emo-text-color-glyph-reuse`・`parallel-visual-script`・`surface-overflow-draw`・`crate-tangle-owners` が着地した。`ActorKey`・`CueCommand`・`TalkCue` は `dola::cue` から直接引く。
- 今の行数: `actor_present.rs` 987・`actor.rs` 942・`actor_box.rs` 699・`lib.rs` 734・`lookahead.rs` 403・`actor_decoration.rs` 363・`region.rs` 463。`actor_present.rs` は残り 13 行なので、`arrange_lines` を移すタスク 1.3 を、足す仕事より先に行う。
- `lib.rs` の純粋な層の数は 126（設計は 122）。9 本足すと 135 になる。
- 触るファイル: 設計の File Structure Plan のとおり。`crates/areka-emo-text/src/` に新しいファイルを足し、`crates/areka-parsers/src/balloon/{model,parse,mod}.rs` と `doc/compat-architecture.md` §8 を直す。依存は足さない。
- 規模: 20 タスク。後半（縦中横・字の向き・括弧の詰め）は `text-combine-upright` に分けてある。これ以上は分けない。
- 先に要るもの: 無し。`text-ruby` と `text-combine-upright` は、この spec の設計の上に作る。
- 同じウェーブに置かない相手: `click-wait-tag`（`actor.rs`・`actor_present.rs`・`actor_box.rs`・`lookahead.rs`・`lib.rs`・`balloon/{model,parse,mod}.rs`）と、emo-text に新しいファイルを足す spec の全部。
- 優先度の区分: A。要件定義のモデル: 済み（実装から始める）。
- 見つけた穴: 設計の「表示しない空白を読む側」の表は、文字の絵の使い回し（`viewbox_draw_glyph_reuse.rs`・`viewbox_draw_pictures.rs`）が入る前に書いた。空文字の字が末尾に在る行をこの 2 本が正しく扱うかを、タスク 1.2 で確かめて表に足す。
- 古くなった記述: 本文 Current State の「`layout.rs` 977 行＝先に分割が要る」（分割は済み・今は 629 行）。
