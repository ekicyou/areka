# Brief: sound-fade-directive

> 依頼の正本: pasta の取り決め（取り決めの版 1）の依頼 04「音」（https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/04-sound.md ・食い違えば pasta のマニュアルの章「ベースウェアとの取り決め」`book/src/reference/baseware-contract.md` が正・0.7.0 に要る・フェーズ 3 の前半〔SSP は 2〕）。音の暫定設計は `doc/ideas/novel-redesign-2026-11-20/04-sound.md`（8 章・9 章の「値を時間で変える」）。

## Problem

- **ゲームの作者**: 曲をフェードイン・フェードアウトし、曲から曲へクロスフェードしたい。正典の `\![sound,option,…,--volume=…]` は音量を瞬時に替えるだけで、フェードの時間を取るオプションもクロスフェードも無い。さくらスクリプトで音量を刻み続けるのは現実的でない。

## Current State

- 正典の音のタグは `sound-canon-tags` が作る。音の単位は「要素の名前と音量を受けて、すぐ置く口」（`option` の `--volume` と同じ道）を出すと決めてある。曲のフェードは「`play` の命令で出し、値を時間で変えるのは dola」と決めてあり、まだ持ち主が無い。

## Desired Outcome

- `\![play,sound,fade,名前,ミリ秒,音量]` で、名前の合う最も新しい音の音量を、今の値から指定の音量へ、命令の時刻から数えて指定の時間で等速に動かす。`\![play,sound,fade,名前,ミリ秒,音量,stop]` なら、終わりに正典の `\![sound,stop,名前]` と同じに止める（知らせも同じ）。
- 音量の数は正典の `--volume` と同じ範囲と意味。
- フェードは後ろを待たせない。
- フェードは音の要素に付く。その音が終わる・止まる・同じ名前の鳴らし直しで替わると、走っているフェードも捨てる。同じ音に新しいフェードが届けば、今の値から始め直す。名前の合う音が無ければ、何もせず記録する。フェードの間に音量を読めば、動いている値を返す。
- 早送りと高速再生では飛ばさない（音は時間で進む）。出し直しの頭では終わりの値へ飛ぶ（`stop` 付きなら止める）。ウィンドウモードを出ても続く。並走が止まっても続く。ゴーストを降ろすと音と一緒に消える。並走の中でも書ける。
- クロスフェードは独自の命令にせず、同じ時刻の命令の組で書ける: `\![sound,loop,new.ogg]\![sound,option,new.ogg,--volume=0]\![play,sound,fade,new.ogg,2000,80]\![play,sound,fade,old.ogg,2000,0,stop]`（`loop` の直後の `option` が最初の音から効くことは `sound-canon-tags` の持ち物）。

## Approach

dola の連続値（値を時間で変える口）を、音の単位の「名前と音量を受けて、すぐ置く口」へつなぐ。命令は `play` の受け口で拾う。フェードの変化は早送りの札（主の流れが始めた変化を終わりの値にする）の対象から外す。値を時間で動かす仕組みを入れる順は、dola との順を含めて、この spec の要件と設計の段で決める。

## Scope

- **In**: `\![play,sound,fade,…]` の読みと受け口・dola の連続値と音量の口のつなぎ・`stop` 付きの終わり・要素に付く寿命と捨て方・始め直し・名前の合う音が無い時・動いている値の読み出し・早送りと高速再生から外す・出し直しの頭の扱い・受け口の表の行・決定論テスト。
- **Out**: 正典の音のタグと音量の口そのもの（`sound-canon-tags`）・値を時間で変える仕組みそのもの（dola・`element-animation-easing`）・区分ごとの音量（SHIORI の持ち物）・台詞と結び付く声・バックログからの聞き直し（依頼に無い）。

## Boundary Candidates

- 命令の受け口（`play` の側）。
- dola の連続値から音量の口へのつなぎ（音の側）。

## Out of Boundary

- フェードの形を選ぶ書き方（等速だけ。足すなら取り決めの版を上げる）。

## Upstream / Downstream

- **Upstream**: `sound-canon-tags`・dola の連続値の口（`doc/ideas/novel-redesign-2026-11-20/07-timed-values.md`）。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし（`sound-canon-tags` の上に積む）。
- **Adjacent**: `sound-canon-tags`・`talk-fast-forward`（早送り・高速再生・出し直し）・`parallel-visual-script`（並走の中でも書ける）。

## Constraints

- 区分 A（pasta の取り決めの依頼・開発者の承認）。`play` の命令なので、v0.3.0 より後。版はノベルゲーム基盤の段（v0.5.0・暫定）。
- 規模の見立て: S〜M（5〜8 タスク）。Opus。
- 正典のタグに areka だけのオプション（`--fade`）を足さない（立場の 4）。時刻は正確に（フェードの時計は命令の時刻から）。
- 失敗を黙って捨てない。メッセージボックスは出さない。
