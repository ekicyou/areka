# Brief: balloon-markers

> 2026-10-01 `/kiro-discovery`（シェル内バルーン）で起票。roadmap「シェル内バルーン」節。開発者指示「未実装だった項目も、実装が必要な spec として今回の最終作成 spec に含めて」。普通のバルーンにもシェル内バルーンにも効く**正典の実装**。本文の file:line は起票時（main `35209987`）の実測＝着手時に引き直すこと。

## Problem

- シェル内バルーンは「バルーンの中身はすべて互換」と決めた（`shell-balloon`）。ところがバルーンの descript.txt の印の類は、**普通のバルーンでもまだ 1 つも動いていない**。網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` で次がすべて `absent`:
  - `arrow.filename`・`arrow0/1.x/y`（スクロールできるときの矢印）
  - `onlinemarker.filename/x/y/interval`（通信中の印）
  - `sstpmarker.filename/x/y`（SSTP で来た台詞の印）
  - `number.font.*`・`number.xr/y`（ファイル受信の進み具合・`\![set,balloonnum,ファイル名,現在,最大]`＝これも `absent`・**引受先なし**）
  - `sstpmessage.font.*`・`sstpmessage.x/xr/y`（SSTP の送り主の表示・**引受先なし**）
- 印の画像の系列（`arrow*.png`・`sstp*.png`・`online*.png` ほか）の解決も無い（`balloon-canon-residue` 項目 1）。

## Current State

- バルーンの descript.txt の読み手（`crates/areka-parsers/src/balloon/parse.rs`）は上のキーを持っていない（着手時に確かめる）。系列の解決は `crates/areka-emo-present/src/balloon.rs` の `SeriesFamily`（本体の系列だけ。複数の旧名の配列は設計済み＝装飾の系列は表の行の追加で乗る）。
- スクロールは自動だけ（最新の行が常に見える）。手動で戻す手段（矢印のクリック・ホイール）は無い（`crates/areka-emo-text/src/viewbox.rs`・`layout.rs` の visible window）。
- 通信: ネットワーク更新（`network-update` 完了）は通信の始まりと終わりを持つ＝印のきっかけはある。SSTP の受信は無い（roadmap「α 後」の予約・本起票で登記だけの行を立てた）。

## Desired Outcome（2026-10-01 開発者確定）

- **矢印と手動スクロール**: 押し出された文字が残っているとき `arrow0`（上／縦書きでは右）・`arrow1`（下／縦書きでは左）の印を出し、矢印のクリックとホイールで手動スクロールできる。縦書きでの矢印の意味は ukadoc `vertical` の項（右・左へのスクロール）に従う。
- **通信中の印**: ネットワーク更新の通信中に `onlinemarker` を出す（`interval` で点滅）。
- **ファイル受信の進み具合**: `\![set,balloonnum,ファイル名,現在,最大]` と `number.*` の表示。
- **SSTP の 2 項目は表示だけ作る**（開発者確定 (a)）: `sstpmarker`・`sstpmessage` を描けるようにし、「SSTP で届いた台詞」という目印と送り主の名前を受け取る口だけ用意する。試験では目印を直接渡して確かめる。**実際に画面に出るのは SSTP の受信が入ってから**（登記だけの行「SSTP の受信」）。
- **印の画像の系列**: `SeriesFamily` に装飾の系列の行を足す（旧名の段・スコープごと）。`clickwait*` の系列も同じ仕組みで解けるようにする（印を出すのは `talk-fast-forward`）。
- シェル内バルーンでも同じ印が同じ規則で出る（位置は箱の左上を (0,0) として読む）。

## Approach

- 印は文字の層の上に重ねる小さな絵として扱い、位置のキーは箱（普通のバルーンなら絵の大きさ）に対して読む（負の値は反対側の端から）。
- SSTP の目印は台詞の付帯情報（出どころ）として台本の入り口に持たせ、今は常に「SSTP でない」を流す縮退の口にする（完全語彙＋縮退の口＋追跡の行＋roadmap 明記）。

## Scope

- **In**: 上の 5 群のキーと `\![set,balloonnum]`、印の画像の系列（`balloon-canon-residue` 項目 1 を引き取る）、手動スクロール、網羅台帳の更新、決定論テスト。
- **Out**: SSTP の受信そのもの・`\x` と `clickwaitmarker` の振る舞い（`talk-fast-forward`）・押し出しのフェード（`balloon-scroll-fade`）・面の偶奇と左右向き・`defaultsurface`・`\![reload,balloon]`・`balloonc*`・多面の検体（`balloon-canon-residue` の項目 2〜6 のまま）。

## Boundary Candidates

- 系列の解決（`areka-emo-present`）と、印の配置と描画（`areka-emo-text` または present の重ね）と、きっかけの配線（更新の通信・`balloonnum`・SSTP の縮退の口）と、手動スクロール（`viewbox`）。

## Out of Boundary

- 自動スクロールの規則そのもの（正典どおり・変えない）。

## Upstream / Downstream

- **Upstream**: `shell-balloon`（シェル内バルーンの箱の上でも同じ規則にするため、箱の形が決まってから）。数字の表示のフォントは `balloon-font-file` の読み手を通る（機能の前提ではない）。
- **Downstream**: `balloon-scroll-fade`（同じスクロールの部分を触る＝直列）。SSTP の受信（登記だけの行）が入ると SSTP の 2 項目が実際に出る。

## Existing Spec Touchpoints

- **Extends**: `balloon-canon-residue`（項目 1「装飾の系列」を本 spec が引き取る＝同 brief へ追記済み）。
- **Adjacent**: `talk-fast-forward`（`clickwait*` の系列を共用）・`network-update-canon-order`（通信のイベントの順序）。

## Constraints

- `viewbox.rs` 871 行・`layout.rs` 977 行＝新しいファイルで足す。1 ファイル 1,000 行。
- 決定論テスト網羅は必達。印の画像の検体はリポジトリ内に作る（既定バルーン `StayseeBalloon` が装飾の系列を持つかは着手時に確かめる）。（2026-10-30 から既定は `areka-balloon`。`StayseeBalloon` は配布物に同梱する選べるバルーン）


---

## 2026-10-10 `/kiro-discovery`（自前の既定バルーンと検体「どっとさくら」）からの申し送り

- **議題を 1 つ足す＝オンラインの印を 1 枚の動く絵でも持てるようにする**。開発者の指示（2026-10-10「online0.png などのアニメは動画 webp などで実現する」）で、areka 自前の既定バルーン（`default-balloon-selfmade`）はオンラインの印を連番でなく 1 枚の動く WebP で持つ。正典は `onlinemarker.filename` の名前に 0 からの連番を足して読み、`onlinemarker.interval`（既定 500 ミリ秒・50 未満は不可）で切り替える。1 枚の動く絵（動く WebP・APNG）は areka の拡張になるので、決めること: 連番が 1 枚だけでその絵が動く絵のとき、こまの時間は絵の中の時間割りを使うか／`onlinemarker.interval` を書いたときどちらが勝つか／連番と動く絵が混ざったときの扱い。動く絵を読んで時刻どおりに回す仕組みは面の絵で着地済み（完了 `areka-P0-animated-image-playback`）。
- **名前の探し方は `balloon-webp-names` の 1 か所を通す**。同 spec が「名前から絵のファイルを探す」所をまとめ、`.png` と `.webp` を受ける。印の絵（`arrow*`・`online*`・`sstp`）も同じ所で探せば `.webp` の印を拾える。同じ系列の表（`SeriesFamily`）を触るので、同 spec を先に着地させる。
- **印の検体が 2 つできる**。連番 16 コマのオンラインの印・矢印・SSTP の印を持つ古い作りの検体＝`dot_sakura` の同梱バルーン `bottle`（`areka-P0-dot-sakura-specimen`）。1 枚の動く絵の印を持つ検体＝新しい既定バルーン（`default-balloon-selfmade`）。Constraints の「印の画像の検体はリポジトリ内に作る」は、この 2 つで足りるかを着手時に見直す。

## 2026-10-23 `pasta-in-windows-verification` からの申し送り（タスク 5.3・開発者 「0.1.0までに解決しない場合、独立して起票せよ」「原則として、すべての申し送りが0.1.0に解決するのであれば承認する。申し送り漏れはダメですよ。」）

- 棚卸㉑〜㉓の切り方の前半（矢印と手動スクロール・装飾の系列の土台・`arrow*` の旧名の段）を v0.1.0 の新しい spec `balloon-scroll-arrows` へ切り出した（ぱすたの縦書きのバルーンが `arrow0/1` を使う・`verification.md` 10 節）。本 spec に残るのは後半（`onlinemarker`・`number.*` と `\![set,balloonnum]`・`sstpmarker`／`sstpmessage`）で、系列の土台と印の配置は同 spec の物に乗る（前提に同 spec を足す）。規模は 7〜9 の見込み。

## 2026-10-23 棚卸㉙の追記
- **前半は `balloon-scroll-arrows`（v0.1.0）へ移った**: `arrow.filename`・`arrow0/1.x/y`・矢印のクリックとホイールの手動スクロール・装飾の系列の土台（emo-present の `balloon.rs` の `SeriesFamily` の装飾の行と旧名の段）は同 spec の物。本文の Problem の `arrow*` の行・Desired Outcome の「矢印と手動スクロール」・Scope の In の「手動スクロール」・Constraints の `viewbox.rs`／`layout.rs` の行は、もう本 spec の範囲ではない。
- **本 spec に残るもの**: `onlinemarker.*`（1 枚の動く絵で持つ議題を含む）・`number.*` と `\![set,balloonnum,…]`・`sstpmarker.*`／`sstpmessage.*`（表示と縮退の口だけ）。棚卸㉓の後半（仮の名前 `balloon-status-markers`・7〜9）の一覧がそのまま本 spec の範囲。
- **Upstream に `balloon-scroll-arrows` を足す**（系列の土台と印の配置に乗る）。本文 Upstream の `shell-balloon` は完了済み。`balloon-scroll-fade` は本 spec でなく `balloon-scroll-arrows` を待つ。
- **Downstream の「SSTP の受信（登記だけの行）」は 2026-10-23 に `sstp-receive` として起票した**。`sstpmarker`／`sstpmessage` が画面に出るのは同 spec の後。縮退の口は同 spec が本物の値でつなぐ。
- 議題: 棚卸㉑〜㉓の ⑴〜⑷（箱の印の絵の引き先・手動で戻している最中・印を描く層・時間切れ）は `balloon-scroll-arrows` へ移った＝本 spec はあちらの答えに従う。本 spec に残るのは 10-10 の「オンラインの印を 1 枚の動く絵でも持つ」の 1 件。
- 要件定義のモデル: 棚卸㉓の Fable は前半の分かれ目が理由だった。後半だけになったので Opus。

## 2026-10-29 `default-balloon-selfmade` からの申し送り（要件 3.7）

- **1 枚の動く絵のオンラインの印の検体ができた**。新しい既定バルーン「areka バルーン」（フォルダ名と `id` は `areka-balloon`）の書庫 `vendors/sample_ghost/areka-balloon.nar` の中にある。試験からは `sample-ghost-kit` の名前 `areka-balloon` で取り出す。
- **オンラインの印**: `online0.webp` の 1 枚（77×36・3 コマ・1 コマ 300 ミリ秒・終わりなく繰り返す）。`descript.txt` は `onlinemarker.x/y` だけを書き、`onlinemarker.filename`・`onlinemarker.interval` は書かない＝既定の `online` の連番の 0 番目に収まる。10-10 の議題「連番が 1 枚だけでその絵が動く絵のとき」の形そのもの。コマの時間は絵の中の時間割りを使うつもりで作った（決めるのは本 spec）。
- **矢印と SSTP の印**: `arrow0.png`・`arrow1.png`（11×10）と `sstp.png`（7×9）・どれも α 付きの PNG。位置は `arrow0/1.x/y`・`sstpmarker.x/y` に書いた（矢印は `balloon-scroll-arrows` の持ち物）。
- **測っていないこと**: SSP が `.webp` の名前の印を読むか（`default-balloon-selfmade` の research.md 9.2 の 2）は測っていない。SSP で同じ印が出るかを比べるなら、ここから測る。

## 2026-12-03 `balloon-webp-names` からの申し送り

- **名前の判定の置き場と形が変わった**: 判定は `crates/areka-emo-present/src/image_name.rs` に移った。`face_digits_of(接頭辞, 名前, 拡張子の並び)` は（数字列, 並びの中の位置）を返し、番号の無い名前は `plain_image_rank(名前の幹, 名前, 拡張子の並び)` が並びの中の位置を返す。並びは `PNG_OR_WEBP`（`.png` が先）と `PNG_ONLY`（シェルの面）の 2 つ。
- **印の選びの鍵**: `balloon_marker.rs` の `select_marker_names` は（番号, 候補の位置, 拡張子の位置）、`select_single_marker_name` は候補ごとに（拡張子の位置, 名前）の最小を採る。オンライン・SSTP の印を同じ選びに載せるなら、族の表に行を足して `PNG_OR_WEBP` を渡せば `.webp` の名前と「同じ名前・番号なら `.png` が先」が付いてくる（族と呼び手は `balloon-webp-names` では足していない）。
- **動く WebP の印の 1 枚読み**: 1 枚読み（`WicDecoderArm` の `decode`）で中身が WebP の絵を読むと `image` で読み、動く WebP は動きの 1 枚目になる。オンラインの印を 1 枚の動く絵として動かすなら、1 枚読みでなく動く絵の読み（`image_arm` の全コマ）を通す必要がある＝本 spec の議題。
- 参照先: `.kiro/specs/completed/balloon-webp-names/design.md` の「ImageName」「MarkerSelect」「WicArmDispatch」の節。

## 2026-12-03 `bottom-row-text-clip` からの申し送り

- 見える窓（`crates/areka-emo-text/src/layout.rs` の `visible_window_scaled` と `slide_ink_inside`）は、横書きの最下行の字のインクが文字の領域の下端を越えた分だけ、見えている行をまとめて上へ寄せる。寄せた位置は描く拡大率の装置の画素の境へ切り上げる。寄せると最上行のインクが上端より上に出るときだけ 1 行送る。手動の送り（矢印）の位置には寄せを足さず、最後の位置（自動の窓へ戻る所）だけが寄せた窓になる。
- `scroll_marker::window_for` は末尾に拡大率（`&ScaleContract`）を受ける。
- `PositionedLine` に `ink_overhang`（インクの下端が行の矩形の下端より外にある量）と `ink_top_inset`（行の矩形の上端から字のインクの上端までの量）が増えた。どちらも横書きだけで、縦書きは 0。
- 参照: `.kiro/specs/completed/bottom-row-text-clip/design.md` の「設計の討議で決めたこと」8 と「純粋層 > LineInkCount」。
- 見直しが要る論点: 送りの印（矢印）を出すかの判定と、印の位置の基準。寄せは送りの量（`block_offset`）に入るので、寄せた窓では最上行が少し上へずれている。

## 2026-12-04 棚卸㊽の再測定（main 4e3bc523）
- **前提の変化**: 前半の `balloon-scroll-arrows` は着地した（矢印のキーは `crates/areka-parsers/src/balloon/marker.rs`、印の絵の選びは emo-present の `balloon_marker.rs`〔`clickwait` の族もここ〕、矢印の絵は emo-text の `marker_surface.rs`、手動の送りは `scroll_marker.rs`）。入力は `crates/areka-input/src/` へ、`\!` の受け取り手の表は `crates/areka-runtime/src/consumer_ledger.rs` へ、`\![update…]` の受け口は `crates/areka/src/update/update_cue.rs` へ移った。`onlinemarker`・`sstpmarker`・`sstpmessage`・`balloonnum` のキーは今も読み手に無い。`bottom-row-text-clip` の寄せの論点は矢印の側の話で、本 spec の範囲には及ばない見込み。
- **触るファイル**: 読み手の `balloon/marker.rs`（128）・`model.rs`（794）・`parse_tests.rs`（919）か新しいファイル、emo-present の `balloon_marker.rs`（400・族の表に行を足す）、emo-text の `marker_surface.rs`（430）・`state.rs`（719・`balloonnum`）と、数字と送り主の名前の字を描く新しいファイル（足すなら `lib.rs` の席）、受け取り手の表 `consumer_ledger.rs`（403）と一致の検査 `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs`、通信の始まりと終わりの配線（本体の `update/` の `desk.rs`・`worker.rs` の見込み）、動く絵の印は `image_arm` の全コマの読みと時計、台帳 `assets.toml`。
- **規模**: 8〜12（棚卸㉙の 7〜9 に、1 枚の動く絵のオンラインの印を時刻どおり回す分を足した）。
- **先に要るもの**: 働きの前提は満たした（`balloon-scroll-arrows`・`balloon-webp-names`）。先頭ではない: 文字とバルーンの列で `range-choice-tag` → `link-context-copy` → `balloon-link-hover` → `balloon-font-file` → `text-typesetting` → `talk-fast-forward` の後。ファイルでも `talk-fast-forward`（`balloon_marker.rs`）・`text-typesetting`・`sstp-receive`（`consumer_ledger.rs`＝`\!` の名前を足す spec は互いに直列）と重なる。印を描く道と動く印の時計は v0.2.0 の改造（合成と描画の道・時刻）の中＝v0.2.0 の間は挟まない。SSP が `.webp` の名前の印を読むかを測ることと、実機の確かめが残る。
- **優先度の区分**: A のまま（開発者の指示で起票）。
- **要件定義のモデル**: Opus のまま。
- **分割の案**: なし（棚卸㉙で切り出し済み）。
- **見つけた穴・古くなった記述**: Problem の `arrow*` の行・Constraints の `viewbox.rs`／`layout.rs` の行は範囲の外（棚卸㉙の追記のとおり）。roadmap の spec の一覧（553 行目）は今も `arrow*` と手動スクロールを範囲に書き、依存は `areka-P0-shell-balloon` だけ。554 行目の `balloon-scroll-fade` の依存は `balloon-markers` のまま（正しくは着地済みの `balloon-scroll-arrows`）。927 行目の「印（矢印・オンライン・SSTP）と数字はまだ 1 つも出ない」は、矢印が出るようになったので古い。

## 申し送り（mcp-ssp-catch-up の起票より・2026-12-04）

- MCP の `dump_balloon` の `hide`（`balloonmarker`＝SSTP の印か `\![set,balloonmarker]` の文・`balloonnum`＝`\![set,balloonnum]` の文）は `mcp-ssp-catch-up` が受け口と描き直しの道を作る。この spec で印と数を描くようになったら、`hide` で除いた絵からそれが消えることを確かめるテストを足す。

## 申し送り（`text-combine-upright` より・2026-12-24）

- 後に着地する側が、`bake_tile` から切り出す `draw_line_text` の直後で、縦中横などの重ねを描くようにする。
- 出どころ: `text-combine-upright/design.md`「着地の順と重なり」。

## 申し送り（`crate-tangle-owners` より・2026-12-24）

- `areka-sakura`・`areka-kanade`・`areka-ghost` では、別のクレートの型を再公開しない。`SstpShow` は `areka_talk::SstpShow` を直接引き、`areka-emo-text` に `areka-talk` の依存の行を足す。
- 設計の「SSTP の値は `areka_sakura::contract` の再公開で受ける」とタスク 3.2 に合わない。実装を始めるときの /kiro-validate-design で直す。
- 出どころ: `crate-tangle-owners/design.md`「再公開を足す 5 本」。`crate-tangle-owners` が先に着地していれば、設計の文は向こうが直している。

## 申し送り（`emo-text-color-glyph-reuse` より・2026-12-25）

- 行の見た目を変える入力を足したら、行の鍵 `LineKey` にも入れる。入れないと、台詞の切れ目で残した行が古い見た目のまま出る。
- 縁の画素が描き先の絵の寸で変わる描き（字より先に塗る帯・細い線・大きい字など）を足したら、`LineDraw::needs_exact` に入れる。絵は控えから借りるので、寸の違う絵に描くと縁の画素が変わりうる。
- 参照: `.kiro/specs/completed/emo-text-color-glyph-reuse/design.md` の「Revalidation Triggers」。
