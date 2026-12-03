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

## 2026-10-02 棚卸⑳の再測定（main `03e8d7d6`・α 完成宣言の後）

- 規模 M〜L（14〜19 タスク）。文字まわりの直列の列（`shell-balloon` の後）。
- 合っていた点: `SeriesFamily`（emo-present の `balloon.rs`）は旧名の列を積める・パーサにこれらのキーは無い。既定バルーン（Staysee）には `arrow0/1.png`・`online0〜8.png`・`sstp.png`・`marker.png` が在り、`clickwait*` と数字の画像は無い。（2026-10-30 から既定は `areka-balloon`。`StayseeBalloon` は配布物に同梱する選べるバルーン。`areka-balloon` は `arrow0/1.png`・`sstp.png`・動く `online0.webp` を持ち、`marker.png`・`clickwait*`・数字の画像は無い）
- **触るファイル**: `crates/areka-parsers/src/balloon/{model.rs 774, parse.rs}`（キーが多く 850 行を超えうる＝新しいファイルへ）・emo-present の `balloon.rs`・emo-text の `viewbox` 系・`layout` 系（`visible_window`）・`actor` 系・`state.rs`（`balloonnum`）・`crates/areka/src/input_events/` のバルーン（矢印のクリックとホイール）・通信のきっかけの配線（`emo2_boot/update_cue.rs` か `crates/areka/src/update/`）・台帳。


---

## 2026-10-04 棚卸㉑の再測定（main `634032f6`・C2 の着地の後）

- 規模: L（16〜20 タスク）＝20 の直前。箱で出す分（下記）を足すと超えうる＝**要件の段で超えたら切る**。切り方: ①「矢印と手動スクロール（`arrow*`・矢印のクリック・ホイール）＋装飾の系列の土台（`SeriesFamily` の行・`clickwait` を含む）」M（10〜12）→ ②「通信中・数字・SSTP の印（`onlinemarker`・`number.*`／`\![set,balloonnum]`・`sstpmarker`／`sstpmessage` の表示だけ）」S〜M（7〜9）。①が先（`balloon-scroll-fade` は①だけを待てばよい）。
- 前提の状態: `shell-balloon`（PR#227）着地済み＝満たす。
- 崩れた前提／古くなった位置:
  - 分割での移り先: 見える範囲の計算は `layout.rs` の `LayoutEngine::visible_window`、送りの計画は `viewbox.rs`（`ScrollPlanner` の前半）と `viewbox_diff.rs`（描き直す範囲）、描画は `viewbox_draw_render.rs`、1 コマの流れは `actor_present.rs`。矢印のクリックは `input_events/balloon_pressed.rs`、純関数の判定は `input_events/balloon.rs`（`hit_choice_row`・`click_selection` ほか）。
  - **ホイールは入力の口から無い**（`balloon_pressed.rs` の doc に「wheel/keyboard は本 spec 未実装」）＝バルーン窓のホイールの受け口を新しく作る。
  - **箱（シェル内バルーン）**: 箱の位置と大きさは `actor_box.rs`（`ShownBox`）が持ち、箱への押下は `input_events/shell_box_handler.rs` → `shell_box.rs` の `judge_box_click` を通る。箱の上の矢印のクリック・ホイールはこの道に足す。箱は描画を普通のバルーンと共有するので印の重ね方は 1 つで済むが、**印の画像（`arrow0.png` ほか）をどのフォルダから引くか**は箱では決まっていない（普通のバルーンはバルーンのフォルダ。箱はシェルのフォルダか、今のバルーンのフォルダか）。
  - キーは今もパーサに無い（`areka-parsers/src/balloon/validation_tests.rs` が「accessor が無い」ことを記録している＝キーを足すとこの記録の意図を書き換える）。箱は `areka-emo-compose/src/boxes.rs` で同じ `balloon::parse` を通るので、キーを足せば `balloon.名前`ブレスにも自動で書ける。
  - 通信のきっかけは `emo2_boot/update_cue.rs`（`UpdateCueSink`）と `crates/areka/src/update/`。
- 触るファイル（並走の照合用）:
  - `crates/areka-parsers/src/balloon/{model.rs（774 行＝新しいファイルへ）, parse.rs, validation_tests.rs}`
  - `crates/areka-emo-present/src/balloon.rs`（`SeriesFamily` の行）
  - `crates/areka-emo-text/src/{layout.rs, viewbox.rs, viewbox_diff.rs, viewbox_draw_render.rs, actor.rs, actor_present.rs, actor_box.rs, state.rs（`balloonnum`）}`＋新規（印の配置）＋`lib.rs`
  - `crates/areka/src/input_events/{balloon.rs, balloon_pressed.rs, shell_box.rs, shell_box_handler.rs}`＋ホイールの新しい受け口
  - `crates/areka/src/emo2_boot/update_cue.rs` か `crates/areka/src/update/`
  - 検体（`clickwait*`・数字の画像は既定バルーンに無い）・`doc/ukadoc-coverage/ledger/assets.toml`
- 議題（答えで作業が変わるものだけ）:
  1. 箱の印の画像をどのフォルダから引くか（シェルのフォルダ／今のバルーンのフォルダ）。答えで系列の解決の入力が変わる。
  2. 手動で戻している最中に新しい文字が来たときの扱い（最新へ戻すか、戻したままか）。`balloon-scroll-fade` の押し出しの判定にも効く。
- 見つけた穴: なし。


---

## 2026-10-05 棚卸㉒の再測定（main `f26aa1c1`・C3 の着地の後）

- 規模: L（16〜20 タスク）。要件の段で 20 を超えたら㉑の切り方（① 矢印と手動スクロール＋装飾の系列の土台 → ② 通信中・数字・SSTP の印）で切る。
- 前提の状態: 満たす（`shell-balloon`）。列の上では `talk-fast-forward` の後。`clickwait*` の系列は先に着地した方が作る（列の順なら `talk-fast-forward`）。
- 崩れた前提／古くなった位置:
  - **㉑の「箱への押下は `judge_box_click` を通る・ここに足す」は不正確**（C3 の前からこの形）。押下の結論（「シェルの操作／選択で使った／中断を禁じる区間／中断」の 4 値）の順を決めるのは `input_events/shell_box.rs` の `judge_box_press`、呼び手は `input_events/user_break.rs` の `on_box_press`。`judge_box_click` は選択肢の確定だけを返す。箱の矢印のクリックは `judge_box_press` に結論を足す＝**`user_break.rs` も触る**。
  - **ホイール**: wintf の `PointerState` には 1 フレームだけ有効な `wheel`（`WheelDelta`・`ecs/pointer/systems.rs` が毎フレーム消す）が既にある。受け手の型（押下の `OnPointerPressed` のようなもの）は無く、areka はどこでも読んでいない。バルーン窓と箱の `PointerState.wheel` を毎フレーム読む仕組みを areka 側に足せば wintf は触らずに済む見込み（受け手の型を wintf に足すなら wintf も触る）。
  - 印をどこで描くかの材料: MCP の `dump_balloon`（C3・`mcp-dump-images`）は背景の絵に**文字の面だけ**を重ねて返す（`mcp/dump_balloon_overlay.rs` の `overlay_text`）。印を文字の面の中に描けば写り、emo-present の別の絵で重ねると写らない（`talk-fast-forward` の印と同じ答えにする）。
  - C3 は emo-text の `viewbox.rs`（注記だけ・460 行）と `actor.rs`・`actor_box.rs`（`shell-balloon-frame-align`）を書き換えた。Constraints の「`viewbox.rs` 871 行・`layout.rs` 977 行」は分割の前の数（今は `layout.rs` 489 行）。箱の四角は `actor_box.rs` の `shown_boxes`（C3 の後は「シェルの窓がいま表示している絵」に従う）。
  - キーは今もパーサに無い・既定バルーンの画像の有無（`clickwait*` と数字の画像は無い）は㉑のまま。emo-present の `balloon.rs` の `SeriesFamily` は本体の系列だけで、注記に `arrows`→`arrow` の旧名の段の書き方がある。
  - `lib.rs` は src の全部の `.rs`（テストの兄弟ファイルも）を一覧に載せないと赤（純粋の数は 71 で固定）＝印の配置の新しいファイルを足すと `lib.rs` を触る。
- 触るファイル（並走の照合用）:
  - `crates/areka-parsers/src/balloon/{model.rs（774 行＝新しいファイルへ）, parse.rs, validation_tests.rs}`
  - `crates/areka-emo-present/src/balloon.rs`（`SeriesFamily` の行）
  - `crates/areka-emo-text/src/{layout.rs, viewbox.rs, viewbox_diff.rs, viewbox_draw_render.rs, actor.rs, actor_present.rs, actor_box.rs, state.rs, lib.rs}`＋新規（印の配置）
  - `crates/areka/src/input_events/{balloon.rs, balloon_pressed.rs, shell_box.rs, shell_box_handler.rs, user_break.rs}`＋ホイールの新しい受け口（`input_events/mod.rs` の結線に 1 行の見込み）
  - `crates/areka/src/emo2_boot/update_cue.rs` か `crates/areka/src/update/`
  - 印を文字の面の外で描くなら `crates/areka/src/mcp/dump_balloon*.rs`
  - 検体・`doc/ukadoc-coverage/ledger/assets.toml`
- 議題（答えで作業が変わるものだけ）: ㉑の 2 件のまま。⑶ 印を文字の面の中で描くか emo-present で重ねるか（`talk-fast-forward` が先に決めていればそれに従う）。
- 見つけた穴: なし。軽微: ㉑の「`judge_box_click` に足す」の書き方と Constraints の古い行数（上記）。
- 並走の判定（厳しめ）: `budoux-reveal-reflow`（`actor_present.rs`・`state.rs`）・`balloon-font-file`（`actor.rs`・`actor_box.rs`・`viewbox_draw_render.rs`）・`anchor-tag-canon`・`talk-fast-forward`・`text-typesetting`・`balloon-canon-residue`（emo-present の `balloon.rs`）とは重なる＝並べない。`balloon-lifecycle-events` とは重なり 0。


---

## 2026-10-10 棚卸㉓の再測定（main `ee3af616`・C4 の着地の後）

- 前提の変化:
  - バルーンの読み手（`crates/areka-parsers/src/balloon/`）・スクロールの計画（emo-text の `viewbox.rs`・`viewbox_diff.rs`）・描画（`viewbox_draw_render.rs`）・入力（`crates/areka/src/input_events/`）は C4 で 1 行も動いていない。emo-present の `balloon.rs` は `self-alpha-declaration` が透過の宣言の所だけを触り、系列の表 `SeriesFamily` は本体の系列だけのまま。棚卸㉒の位置はそのまま当たる。
  - `budoux-reveal-reflow`（10-06 着地）で `actor_present.rs` の「区切り → 配置」が `arrange_lines` へ切り出された。手動で戻した位置は、その後ろの「見える範囲」（`layout.rs` の `LayoutEngine::visible_window`）に足す形で、先読みには触れない。
  - `mcp-dump-images-residue`（10-06 着地）で emo-text の `surface.rs` が 995 行になった。印を文字の面の中で描く案でも `surface.rs` には足さない（新しいファイルへ）。
  - `mcp-author-tools`（10-08 着地）で、台本の検査が `\!` の受け取り手の表に無い名前を「知らない命令」と答える。`\![set,balloonnum,…]` は表（`crates/areka/src/emo2_boot/consumer_ledger.rs`・943 行）に 1 行と、一致の検査（`consumer_ledger_agreement_tests.rs`）に見本が要る。
  - `balloon-lifecycle-events`（10-08 着地）で、バルーンの時間切れはトークの終わりから数える（`emo2_boot/balloon_visibility*.rs`）。読み返すために手動で戻している最中に時間切れで隠れてよいかが新しい論点。
- 触るファイル: 棚卸㉒の一覧に、受け取り手の表の 2 本を足す（時間切れを止めるなら `emo2_boot/balloon_visibility*.rs` も）。印の配置と読み手のキーは新しいファイル＝**emo-text にファイルを足す**（`lib.rs` の席を使う）。
- 規模: 18〜22 タスク（棚卸㉒は 16〜20）。
- 分割の案: 20 をまたぐ。要件の段で超えたら、棚卸㉑の境界で次の 2 本に切る（一度も切り出していない spec）。
  - 前半 `balloon-markers`（矢印と手動スクロール・装飾の系列の土台・11〜13）: `balloon/{model,parse,validation_tests}.rs` と読み手の新しいファイル・emo-present の `balloon.rs`・emo-text の `layout.rs`・`viewbox.rs`・`viewbox_diff.rs`・`viewbox_draw_render.rs`・`actor.rs`・`actor_present.rs`・`actor_box.rs`・新しい印の配置・`lib.rs`・`input_events/{balloon,balloon_pressed,shell_box,shell_box_handler,user_break}.rs` とホイールの受け口。
  - 後半（仮の名前 `balloon-status-markers`・通信中の印・数字・SSTP の印・7〜9）: 読み手の同じファイル・emo-text の `state.rs` と印の配置のファイル・`emo2_boot/update_cue.rs`・受け取り手の表の 2 本・台帳。`balloon-scroll-fade` は前半だけを待てばよい。
- 先に要るもの: 働きの前提は満たした（`shell-balloon`）。列の順は `talk-fast-forward` の後（`shell_box.rs`・`user_break.rs`・emo-present の `balloon.rs` が重なる）。
- 優先度の区分: A（開発者指示「未実装だった項目も、実装が必要な spec として今回の最終作成 spec に含めて」）。
- 要件定義のモデル: Fable（箱の印の画像の引き先・手動で戻している最中の扱い・縦書きの矢印＝開発者に決めてもらう分かれ目が多い）。
- 議題: 棚卸㉒の 3 件のまま。⑷（新）手動で戻している最中の時間切れを止めるか。
- 見つけた穴・古くなった記述: コードの穴は無い。Constraints の行数（`viewbox.rs` 871・`layout.rs` 977）は今 460・502。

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
