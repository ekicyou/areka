# Brief: surface-overflow-draw

> 文法の正本は [doc/keyframe-grammar.md](../../../doc/keyframe-grammar.md)。この spec は 3 章の「動いた絵がサーフェスの外形からはみ出した分も見せる」を作る。

## Problem

areka は、止まっている絵が収まる大きさ（外形）で窓と描画面を作り、その外を描かない。キーフレームで絵を動かすと、跳ねたキャラクターの頭が切れ、上げた腕の先が切れる。今あるシェルで `hop` を使うだけで絵が欠けるので、「どのシェルでも使える」が守れない。

## Current State

- 外形は束縛のときに 1 度だけ求める（`crates/areka-emo-compose/src/plan_extent.rs`）。左上は (0,0) に固定し、負の側は切る。今のコマにも着せ替えの有無にも依らない。
- 切っているのは切り抜きではなく「大きさ」: 描く列の入口の窓枠（`crates/wintf/src/ecs/graphics/visual/systems.rs:455`）・描画面の大きさ（`crates/wintf/src/ecs/graphics/systems/surface.rs:154-199`）・窓の大きさの 3 か所が、どれも外形と同じ。
- 外形が決める物は多い: 計画の大きさと上限・描画面・窓の大きさ・起動時の採寸・当たりの絵の大きさと座標の原点・画面の外の書き出し・バルーンの面の事実。さらに窓の大きさを通して、基準位置（幅の真ん中・下端）・`\![move]` の基準・下端への吸い付き・位置の記憶・バルーンの置き場が決まる（`crates/areka-placement/src/follow/window_move.rs`・`persist.rs`・`crates/areka-runtime/src/move_cue_geometry.rs`・`move_cue_place.rs`）。窓の大きさを読む行は placement・runtime・input で約 40（概数）。
- 描画面の持ち主の位置は 0 でなければならない、という不変条件が在る（`crates/areka-emo-present/src/mount.rs:68-73`）。
- 同じ問題を字の側で解いた前例: `text-reveal-dance` の設計（余白つきの面を別に持ち、受け口の大きさは変えない）。

## Desired Outcome

動いた絵が外形からはみ出しても切れない。止まっているときは今と何も変わらない。立つ位置・位置の記憶・画面の端とタスクバーへの吸い付き・`\![move]` の基準の大きさ・バルーンの置き場・SHIORI へ渡す座標・透明な所のクリックの抜けは、余白が在っても無くても同じ。

## Approach

「見た目の大きさ（余白つき）」と「立つ大きさ（外形）」を別の値に分け、今の外形の値そのものは広げない（広げると上の全部が一緒に動く）。やり方の候補は 2 つ。設計の段で選ぶ。

- **案 a**: 窓を余白の分だけ広げ、立つ矩形を別に持つ。配置の側で「窓の矩形」を読む所を、立つ矩形へ読み替える。
- **案 b**: 立つ窓はそのままで、はみ出した分だけを別の窓に描く。配置は触らないが、重なりの順・追従・面の二重持ちが要る。

推しは案 a。1 枚の窓に収まり、1 フレームのずれが起きない。

## Scope

- **In**: 余白の値と持ち主・窓と描画面を余白つきにすること・配置が読む「立つ矩形」の口・座標の原点の差し引き（クリック・ドラッグ・当たりの名前・SHIORI のローカル座標）・バルーンと文字の位置・DPI と表示倍率・モニタの端・余白がはみ出す先が無いとき・余白の要らないシェルでは 0 にすること・決定論のテストと実機の確かめ。
- **Out**: 絵を動かすこと・外形の数え方そのもの（`element-transform-draw` の議題）・バルーンの窓の余白（`balloon-window-keyframe`。同じ口を使う）。

## Boundary Candidates

- 「立つ矩形」と「見た目の矩形」の口（`areka-placement`）。
- 余白つきの面と座標の差し引き（`areka-emo-present` の `mount.rs`・`presenter/`）。
- フレームの相（`areka-runtime` の `frame/`）。

## Out of Boundary

- ほかのアプリの窓との重なり・窓の吸着（`window-snap`）。

## Upstream / Downstream

- **Upstream**: `window-snap`・`shell-balloon-scale-setting` が配置と倍率の同じ所を触るので、どちらも着地してから始める。
- **Downstream**: `element-keyframe-motion`（これが無いと、動いた絵が切れる）・`balloon-window-keyframe`。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `surfaces-basepos`（宣言された基準位置）・`window-timed-directives`（窓を動かす）・`taskbar-thumbnail`・`menu-thumbnail-preview`（窓の絵を写す）。

## Constraints

- 余白が在っても、透明な所のクリックは後ろへ抜けること。
- 1 フレーム遅らせない。余白が変わるときに窓がちらつかないこと。
- 描画面の面積が増えると GPU のメモリと描き直しが増える。動かさないシェルでは増やさない。
- 規模の見立て: 18〜24 タスク。

- **窓は回さない**。シェル全体の回転・せん断は、するとしても窓の中の絵だけ。位置の記憶・吸い付き・クリックの判定を狂わせないため。
- 最初に要る余白は、element の動き（回転を含む）と、シェル全体の位置・倍率・透過度の分。シェル全体の回転は余白の桁が違う（300×400 の絵を真ん中で 10 度傾けると左右 32・上下 23、1 回転なら左右 100・上下 50）ので、後で足す。

## 要件の段で決めること

1. 余白の大きさの決め方（推し: シェルの定義から動きの幅を見積もって静的に決め、台本から当てたときに足りなければ広げる。上限を置く）。
2. はみ出した不透明な絵がクリックを受けるか（推し: 受ける。見えている物は触れる）。
3. 画面の外の書き出し（MCP の dump）と縮小の絵に、はみ出した分を含めるか（推し: 含めない。大きさが変わると使い手が困る）。
4. ウィンドウの影やキャプチャの道具から見える窓の大きさが変わることを、文書に書くか。

## 申し送り（element-transform-draw より・2026-12-23）

- 後から当てた値（位置・倍率・回転など）で外形の外へ出た分は、今は描かない。外形・窓の大きさ・書き出しの絵の大きさも、値では変わらない（`completed/element-transform-draw/requirements.md` の 10.8・13.4）。当たりの絵も外形の大きさのまま。
- `--scaling` を書いた element定義は、拡大縮小した後の大きさで外形に数える。
- `reduce` の絵が画面の外へ出きると、下の絵を消さなくなる（静的な位置で置いたときと同じ）。論点: 余白を足して外側も描くようになったとき、どこまで出たら「描いていない」とするか。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- 前提の変化: Upstream の `window-snap`・`shell-balloon-scale-setting` はどちらも着地した。働きの上で待つものは無い。
- 立つ大きさを読む所が増えた: 画面の矩形やほかのアプリの窓に座る計算（`crates/areka-placement/src/follow/{osuwari_seat, osuwari_geometry}.rs`・`crates/areka-runtime/src/frame/osuwari_follow.rs`）と、時間つきの窓の指令（同じフォルダの `timed_move.rs`）。どれも「立つ矩形」の側で読む。Desired Outcome の「余白が在っても無くても同じ」に、座る位置を足す。
- 触るファイル: 上のほかは Current State のとおり。`mount.rs` は 373 行・`plan_extent.rs` は 264 行・`window_move.rs` は 933 行（足す分は別のファイルへ）。
- 先に要るもの: 無し。ただし決めること 1 の「シェルの定義から動きの幅を見積もる」は `keyframe-definition` の型を読む。余白の値を外から受ける口だけをこの spec で作り、見積もりを `element-keyframe-motion` に置けば、2 本は同時に設計できる。どちらに置くかを要件の段で決める。
- 規模: 18〜24 タスク。優先度の区分: A。要件定義のモデル: Opus。
- 古くなった記述: Upstream の「どちらも着地してから始める」と、Current State の行の番号・「約 40」。
