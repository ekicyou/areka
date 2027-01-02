# Brief: element-keyframe-image

> 文法の正本は [doc/keyframe-grammar.md](../../../doc/keyframe-grammar.md)。この spec は 3 章の `image`（画像と子エレメントの差し替え）を作る。

## Problem

シェルでいちばんよく使われる動きは、まばたき。多くの作者は、普段は透明の element を 1 枚置き、アニメーションの間だけ半目と閉じ目を見せる。キーフレームが数の値しか動かせないと、まばたきだけ今までの SERIKO で書くことになり、体や頭の動きと一緒に動かない。

## Current State

- 焼く画像の一覧は、面の element と `import` の欄から作る（`crates/areka-emo-present/src/shell_target.rs:606-634`・`crates/areka-emo-atlas/src/manifest.rs:44-79`）。キーフレームにだけ書いた画像は入らない。
- 子エレメントにあたる物は在る: element の行のファイル名の欄が数字だけなら、その番号のサーフェスが在れば部品として置き、無くて同じ名前の画像が在ればその画像。ただし、見出しの番号が 1 つだけのブレス（`surface200`）の中にその番号を書いた欄は、画像が在れば画像（`crates/areka-emo-present/src/shell_target_digit_image.rs` が読み込みの初めに、画像として読む欄をファイル名へ直す）（`crates/areka-emo-compose/src/nesting.rs:119-129` の `element_kind`・`doc/compat-architecture.md` §8・完了 spec `areka-P0-surface-element-nesting`）。入れ子の表は element の行からだけ数える（`nesting.rs:181-188`）。
- 外形は束縛のときに静的に求める（`plan_extent.rs`）。キーフレームに書いた画像と番号の面は数えない。
- 全透明の絵は `placement: None` になり、命令にも計画の項にもならない（`crates/areka-emo-atlas/src/table.rs:69-75`・`plan.rs:328-342`・`plan_mix.rs:311-313`）。全透明の絵の警告はもう出ない: `balloon-append-tags` が、絵のパスを含む DEBUG の記録 1 つに変えた（`crates/areka-emo-atlas/src/lib.rs` の焼く処理）。この形を変えずに使う。

## Desired Outcome

```
surface0
{
element0,overlay,体.png,0,0
element1,overlay,透明.png,60,40,--keyframe,まばたき
}

keyframe.まばたき
{
target,image
time,150ms
iteration-count,infinite
iteration-delay,2s-6s
frame,0%,目_半.png
frame,33%,目_閉.png
frame,66%,目_半.png
frame,100%,default
}
```

これで、ときどきまばたきする。サーフェスの番号を書けば、その element の一式が子エレメントとして出て、中に書いた動きも働く。警告は出ない。

## Approach

キーフレームに書いた画像と番号を、読み込みのときに焼く一覧・入れ子の表・外形の 3 つへ足す。見せる絵の差し替えは計画の項の絵の差し替えとして扱い、動いている他の値（位置・回転など）は `element-transform-draw` の口がそのまま掛かる。

## Scope

- **In**: 画像の一覧・入れ子の表・外形への追加・全透明の element が動きの受け手になること・差し替えの時刻・`default`・`fill-mode`・子エレメントの中の動き・循環する番号・無い画像の点・element のほかに当てたときの記録・決定論のテスト・`option,shared` の定義の `image`（まばたきを分け合い、表情を替えても拍子が揃ったまま続く。分け合う仕組みは `element-keyframe-motion` が作り、ここでは画像の差し替えがそれに乗ることを確かめる）・実機の確かめ（まばたき）。
- **Out**: 絵を溶かして替える（`cross-fade()`）・台本から当てる命令（`keyframe-script-control`。値の種類としては受けられる形にする）。

## Boundary Candidates

- 読み込みの側（一覧・入れ子・外形）。
- 差し替えの側（動きの台帳から、見せる絵を決める所）。

## Out of Boundary

- 正典のサーフェス全体の差し替え `\s[ID]` と着せ替え `\![bind,…]`。

## Upstream / Downstream

- **Upstream**: `element-keyframe-motion`（台帳と節への当て方）。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `keyframe-script-control`（同じ段・触るファイルが違う見込み）。

## Constraints

- 差し替えでちらつかない・1 フレーム遅れない。
- 間の待ち（2〜6 秒）のあいだ、毎フレームの起床を続けない。
- 全透明の element には、`--clipping` で切り抜いた所が全部透明な element も含める。元の画像に見える所が在れば、キーフレームの切り抜きを別の場所へ当てたときに、その場所を見せる。`element-transform-draw` はこの element を「描いていない絵」として扱い、値を当てても何も描かない。
- `image` の値の数字だけの欄も、element の行と同じに読む（同じ番号のサーフェスが在ればサーフェス、無くて同じ名前の画像が在れば画像。順は `digit-element-surface-first` が決める）。`resolve_digit_images` に、キーフレームに書いた値も通す。番号の書き方は SSP の側との議論で変わることがあるので、読み分けを別に持たない。ただし、自分だけを指す欄（見出しの番号が 1 つだけのブレスの中にその番号を書いた欄）を画像として読む例外は element の行だけのもので、`image` の値には無い（キーフレームのブレスは見出しにサーフェスの番号を持たない）。
- 規模の見立て: 10〜14 タスク。

## 要件の段で決めること

1. 番号の面を見せたとき、その中の着せ替えと SERIKO のアニメーションも動くか（推し: 今の入れ子の決まりのまま）。
2. 外形に数える番号の面の範囲（推し: 今の入れ子の決まりと同じに数える。止まった絵の大きさなので `surface-overflow-draw` の余白ではない）。

## 申し送り（`keyframe-definition` より・2026-12-30）

- 合成シェルが借りたサーフェスのキーフレームも渡る。`image` の値の番号と絵は、定義を書いたシェル（`KeyframeDef::shell`）の物として読む。合成シェルの番号と絵の組への読み替えは、この spec が作る。
- 相手の `image` の値だけが指すサーフェスは、今の取り込み（`shell_weave.rs` の `trace`）がたどらないので、写されない。たどる所もこの spec が足す。
- 出どころ: `completed/keyframe-definition/design.md`「動かす側への渡し方」。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: `keyframe-definition` が着地した。`image` の値は `KeyframeValue::Image`（書かれた綴りのまま）で渡る。`element-keyframe-motion` は設計とタスクまで `main` に在るので、要件と設計は、同 spec のコードを待たずに書ける。実装は同 spec の着地の後。
- 見つけた穴: `element-keyframe-motion` の台帳は、描いた後の計画から相手を求め、値だけを渡す（`MotionOutput::looks`）。`Look` に絵を替える欄は無い。`image` は計画を変え、番号のサーフェスを出すと、その中の相手も増える。計画 → 台帳 → 絵の差し替え → 計画と回るので、同じフレームの中で何回組み直して止めるかを、要件と設計で決める。1 フレーム遅らせる形は採れない。
- 見つけた穴: `keyframe-script-control` とは触るファイルが重なる（`motion/` の `issue.rs`・`ledger.rs` と `frame/keyframe_motion.rs`）。Adjacent の「触るファイルが違う見込み」は古い。実装は順に行う。
- 触るファイル: ほかに `areka-emo-atlas` の `manifest.rs`・`areka-emo-compose` の `nesting.rs`・`plan_extent.rs`・`areka-emo-present` の `shell_target.rs`（990 行。足す処理は別のファイルに置く）・`shell_weave.rs`。
- 規模: 12〜16 タスク。優先度の区分: A。要件定義のモデル: Opus。

## 申し送り（`element-keyframe-motion` より・2027-01-02）

- `motion/playback.rs` の `Playback::start` は `image` に「まだ使えない」を返し、`Playback::sample` は `image` の値に `unreachable!` を置いている。`image` を使えるようにするときは、2 か所とも直す。
- 受けられる相手の表は `motion/issue.rs` の `accepts`。element と置いたサーフェスは「まだ使えない」、まとまりと表示したサーフェス自身は「使えない」を返す。
- 見た目が変わらない時刻を飛ばす決まり（`motion/sight.rs`）は、絵の差し替えを知らない。差し替えた時刻は必ず描くようにする。
- `doc/compat-architecture.md` §8 の「まだ使えないこと」の表に `image` の行が在る。着いたら直す。
