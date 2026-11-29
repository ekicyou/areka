# Brief: balloon-font-file

> 2026-10-01 `/kiro-discovery`（シェル内バルーン）で起票。roadmap「シェル内バルーン」節。普通のバルーンにも効く**正典の実装**。本文の file:line は起票時（main `35209987`）の実測＝着手時に引き直すこと。

## Problem

- **ゴーストとバルーンの作者**: フォルダに同梱したフォントファイル（例: Zen Kurenaido）で台詞を書けない。正典はこれを認めている——バルーンの descript.txt `font.name` は「バルーンのフォルダに置いたフォントファイルも指定可能（SSPのみ）」、`\f[name,…]` は「ghost/master以下や現在のバルーンのフォルダに置いたフォントファイルも指定可能」（例 `\f[name,メイリオ,meiryo.ttf]`）。`number.font.name`・`sstpmessage.font.name`・`communicatebox.font.name` も同じ文言。
- シェル内バルーン（`shell-balloon`）の参考ゴースト「窓際のぱすたさん」は同梱フォントの縦書きが前提。

## Current State

- `crates/areka-emo-text/src/draw_catalog.rs` は `font.name` のカンマ区切りをシステムのフォント集から引く。**`.ttf/.otf/.ttc` は警告を出して意図的に読み飛ばす**（「読み込みは実装しない」）。`draw.rs` の `CreateTextFormat` はフォント集に `None` を渡す＝独自のフォント集・読み込み器はリポジトリに無い。`\f[name]` も同じ規則。
- 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の `font.name` と `sakura-script.toml` の `\f[name]` の状態は着手時に確かめる。

## Desired Outcome

- `font.name` と `\f[name,…]` にフォントファイルを書くと、そのフォントで描かれる（カンマ区切りの優先順は正典どおり。ファイルとファミリ名の混在も可）。
- 探す場所: 普通のバルーンは**バルーンのフォルダ → ゴーストのフォルダ（ghost/master）**、シェル内バルーンは**シェルのフォルダ → ゴーストのフォルダ**（2026-10-01 開発者確定。探し場所の一覧は `shell-balloon` が渡す）。
- **縦書きでも同梱フォントのまま描く**。SSP は縦書きで同梱フォントを環境の標準ゴシックの縦書き用異体へ自動で差し替える（ukadoc `vertical` の項）が、これは GDI の `@` 付きフォントの制約によるもので、DirectWrite には無い＝areka は差し替えない（意図的な差。`doc/COMPAT_ARCHITECTURE.md` §8 に登記する）。
- 読めないファイル・壊れたファイルはログに理由を残し、優先順の次へ進む。

## Approach

- DirectWrite のフォントセット（`IDWriteFontSetBuilder` に `AddFontFile`→`CreateFontCollectionFromFontSet`）でフォルダのファイルをフォント集にし、システムのフォント集と合わせて `CreateTextFormat` へ渡す。新しい外部依存は要らない（`windows` crate の機能フラグの範囲）。
- フォント集はバルーン（とシェル内バルーンのシェル）ごとに作り、資産の差し替え（`shell-balloon-switch` の流れ）で作り直す。

## Scope

- **In**: `font.name`・`\f[name]` のファイル指定（バルーン・ゴースト・シェルの各フォルダ）、`number.font.name`・`sstpmessage.font.name`・`communicatebox.font.name` も同じ読み手を通す（表示そのものは各担当）、縦書きでの扱い、ログ、決定論テスト（試験用の小さなフリーのフォントファイルを検体にする＝ライセンスを `THIRD-PARTY-NOTICES.md` に書く）、網羅台帳の更新。
- **Out**: フォントのインストール（OS への登録）・Web フォントの取得・字形の合成。

## Boundary Candidates

- フォントの読み込みとフォント集の寿命（`draw_catalog.rs` の周り）と、`CreateTextFormat` への受け渡し（`draw.rs`）。

## Out of Boundary

- シェル内バルーンの探し場所の決定（`shell-balloon`）。
- 縦書きの字形の確かめ（`text-typesetting`）。

## Upstream / Downstream

- **Upstream**: α の完成宣言。`shell-balloon` とは並走できる（触るのは `draw_catalog.rs`・`draw.rs` の周り。`shell-balloon` が触る `actor.rs`・`region.rs` と別）。
- **基準のフォルダ**（2026-10-25 起票の `talk-script-metadata`・v0.2.0）: ファイルを指すタグの相対パスは、台本の付帯情報（実行したゴーストの置き場）と、その spec の解く関数 1 つで読む。この spec が先に着地するなら、受け手が自分で `GhostSlot` を引く形にしない（`talk-script-metadata` へ乗り換えやすい口に留める）。
- **Downstream**: `text-ruby`（ルビのフォント）・`balloon-markers`（`number.font.name`・`sstpmessage.font.name`）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `text-align-shadow-canon`・`emo-text-canon-residue`（同じ `areka-emo-text`）。

## Constraints

- `draw.rs` 761 行＝足す量によっては新しいファイルで足す。1 ファイル 1,000 行。
- 試験用フォントの同梱はライセンスの確認を要件で決める（OFL など再配布可のものに限る）。

## 2026-10-03 ウェーブ C3-②（予定・10-03 の組み直し（開発者「1 バグ・2 リリース関係・バルーン関係・アニメーション画像関係・3 その他」））

- 段は「優先」。C3 は C2 の着地で brief が動くので、着手の前に同じウェーブの他の spec と触るファイルを照合し直す（`roadmap.md`「ウェーブ編成」の C3 の行）。

## 2026-10-30 `emo-text-dwrite-fidelity` の着地前の申し送り

- **前提の変化**: `emo-text-dwrite-fidelity` が `FontCatalog`（`crates/areka-emo-text/src/draw_catalog.rs`）の公開の口を変えた。名前は顔 `FontFace`（家族・太さ・幅・斜体）へ解き、`face_for`・`face_or_default`・`face_or` が顔を返す。候補ごとに家族名で引き、無ければ GDI の名前（例「游ゴシック Medium」）で引く。`family_for` は `face_for` の家族名だけを返す薄い口になった。書式は `draw.rs::try_create_format`（顔＋太字・斜体）で作る。
- **この spec への影響**: 「`.ttf` などを読み飛ばす所」と「書式を作る所」の位置と形が変わった。着手時に、同梱フォントを引く計画（読み込んだフォントの名前を候補列で引く所・書式を作る所）をこの口に合わせて引き直すこと。
- **件（申し送り・完了の棚卸で足した）**: 束縛の顔で書式が作れず ＭＳ ゴシック Regular で作り直したとき、計測（`draw_metrics.rs` の `bound_face`）と描画（`viewbox_draw_decoration.rs::apply_font_ranges` の `face_or_default`）は作り直す前の顔を覚えたまま。全滅の計測鍵は失敗した顔で書式を作り直そうとして `Device` の誤りになりうる。直すには `create_text_format` が実際に使った顔を返す形などへ変え、呼び手 3 か所（`viewbox_draw_render.rs`・`DrawExecutor`・`draw_metrics.rs`）を揃える設計の判断が要る。`CreateTextFormat` は名前が無くても失敗しないので、今の作りでは作り直しを決定論の試験で起こせない（偽物を差し込む口が要る）。同梱フォントを読むと書式の作り方が変わる本 spec で、書式を作る所と一緒に扱う。

## 申し送り（talk-script-metadata より・2026-11-28 着地）

- 台本の付帯情報は `areka_talk::TalkMeta`（`runner: TalkRunner { name, place: Option<GhostPlace { master, root }> }`・`sender: TalkSender`）。受け手は `BootCueSink::begin_talk(talk_id, origin, &TalkMeta)` でトークごとに受け取り、そのトークの最初の合図より前に届く。`GhostSlot` を引かずにこれを覚えて使う（作りの例は `crates/areka-session/src/readme/readme_cue.rs` の `ReadmeCueSink`）。
- 相対パスは `areka_sakura::talk_path::resolve(place, written, SearchOrder)`（在る無しを差し替えてテストするなら `resolve_in`）（`areka_ghost::sink` からも再公開）で解く。`SearchOrder::MasterOnly` は ghost/master だけ、`MasterThenRoot` は ghost/master の次にゴーストの最上位を探す。解けないときは `Unresolved::{Empty, NoPlace, NotFound { last_tried }}`（`reason()` が `empty_path`・`no_place`・`not_found`）で、ログに残してから断る。どちらの探し方を使うかはこの spec の要件の段で決める。

## 2026-11-29 棚卸㊻の再測定（main 23083eb1）
- **前提の変化**: `balloon-text-visual-tree` がバルーンの文字の層を wintf の描画の木へ移し、`draw.rs`（846→481 行）・`viewbox_draw_render.rs`（791→626 行）・`actor_present.rs`・`actor_box.rs` を書き換えた。この spec が使う所は残る: `.ttf` などを読み飛ばす所（`draw_catalog.rs` 49 行目の `FONT_FILE_EXTENSIONS`）・箱の探し場所の欄（`actor.rs` 270 行目の `box_font_dirs`・入れ口は `actor_box.rs` 45 行目の `set_box_layout`・読み口 141 行目・本番の読み手は今も 0）・描画の組み立て（`actor_decoration.rs` 48 行目・呼び手は `actor_present.rs` 347 行目）・書式を作る 3 か所（`draw.rs` の `create_text_format` 342・`try_create_format` 370 行目・`draw_metrics.rs` 294 行目・`viewbox_draw_render.rs` の `ensure_format` 462 行目）。探し場所の順は `crates/areka-runtime/src/shell_box_assets.rs` 122 行目の `box_font_search_dirs`（呼び手は `assets.rs` 394 行目）が組む＝前の測りの `emo2_boot/{frame/attach.rs, frame/switch.rs, assets.rs}` は古い。
- **触るファイル**: `crates/areka-emo-text/src/` の `draw_catalog.rs`（370）・`draw.rs`（481）・`draw_metrics.rs`（577）・`viewbox_draw_render.rs`（626）・`viewbox_draw_decoration.rs`・`actor_decoration.rs`（319）・`actor.rs`（833）・`actor_box.rs`（533）、読み込みの新しいファイルと `lib.rs` の一覧（emo-text の 1 本だけの席）、`crates/areka-runtime/src/{shell_box_assets.rs, assets.rs}`、試験用フォントの検体とライセンス文、台帳 `ledger/{assets,sakura-script}.toml`、`doc/COMPAT_ARCHITECTURE.md` §8。依存の追加は無い見込み（`windows` crate の機能の範囲）。
- **規模**: 9〜12 のまま。
- **先に要るもの**: 働きの依存は無い。同じウェーブに置けない相手は `instant-to-interrupt-ticks`（`actor.rs`）・`range-choice-tag`・`text-typesetting`・`talk-fast-forward`（`actor.rs`・`lib.rs` の席）・`text-ruby`（`draw_catalog.rs`・`draw_metrics.rs`）。`compose-f16-precision` も emo-text の描画を触る＝重なりは向こうの設計で確かめる。文字の描画の道は v0.2.0 の改造（描画の道）の中＝v0.2.0 の間は挟まない。
- **議題**（持ち越し）: ⑴ ファイルのフォント集を毎回組むか、ランタイムに 1 つ持って共有するか ⑵ 試験用フォントのライセンスの置き場所 ⑶ 探し場所を `build_actor_render` の引数で渡すか、`ResolvedBalloonText` に載せるか。基準のフォルダは下の申し送りの `TalkMeta` と `talk_path::resolve` に乗る。
- **優先度の区分**: A のまま。
- **要件定義のモデル**: Opus のまま（正典の文言ははっきりしていて、分かれ目は作りの話だけ）。
- **分割の案**: 切らない。
- **見つけた穴・古くなった記述**: 本文 Constraints の「`draw.rs` 761 行」は今 481 行。
