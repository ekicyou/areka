# Brief: sakura-time-directives

> **種別**: 追跡 spec（正典先送りの 4 点セット＝完全語彙＋縮退シーム＋追跡 spec＋roadmap 明記）。④sakura（compile）＋dola（Barrier シーム）帰属。
> **源**: `areka-P0-sakura-dialogue-tags` 要件ディスカッション議題5（2026-07-18 `\!` 汎用キャリア裁定）の compile 側 allowlist 但し書き（同 R4.3 が正本）。敵対的検証（refute-opacity）が「解釈 100% 消費側」の有界反例として確定したクラス。
> **着手ゲート**: M1 外（emo2 実使用は move/bind のみ＝本 allowlist コマンドの使用ゼロ）。これらを使うゴーストの適合が必要になった時に解禁。

## Problem

`\!` 汎用キャリア裁定は「転写は不透明・解釈は消費側」を原則とするが、**compile 自身が第一消費者になるべき時間指令系**が有界（10 個未満）存在する。これらは絶対時刻焼込（`text_playback_duration`・配送時導出は禁忌＝desync・[[areka-dola-absolute-time-sync-broadcast]]）・barrier パラメータ・実行時未確定の待機に構造上干渉し、**消費側の発火時解釈では既焼込の後続 cue 絶対時刻を直せず手遅れ**になる。

M1 は全て汎用 cue として転写（語彙第一級保持）しつつ、compile 追加解釈なし＋消費者不在の良性スキップ（時間効果なし）で縮退する。

## 語彙（完全形・ukadoc 一次 HTML 接地・これが allowlist の全量）

| 群 | コマンド | 干渉の構造 |
|---|---|---|
| **A. テキスト時間指令** | `\![quicksection,true\|false\|数値]`（`\_q` ほぼ互換＝瞬間表示） / `\![set,balloonwait,倍率\|ms指定]`（文字ごとウエイト倍率・スクリプト終了でリセット） | per-char D 焼込の計算そのものを変える |
| **B. script 単位属性→barrier パラメータ** | `\![set,choicetimeout,時間]`（**位置非依存**＝「選択肢より後ろに書いても有効」→ `WaitForChoice{timeout}` へ焼込） / `\![set,balloontimeout,時間]` | cue の区間モデルでは「後方 cue が前方 barrier を書換える」を表現できない＝compile（全 sheet 事前走査）必須 |
| **C. Barrier 級（実行時未確定・自己書換）** | `\![embed,イベント名,r*]`（タグ全体が SHIORI Result で置換され続行＝台本分割＋再調停が必要） / `\![sound,wait]`（=`\_V`） / `\![wait,syncobject,名前,--timeout=]` | 待機長がコンパイル時不可知＝静的絶対時刻タイムラインに直接載らない |
| **D. ブロッキング持続時間引数** | 同期 `\![move]` の時間スロット／`--time`（envelope duration へ転写し offset を進める・moveasync は 0） / `\![set,scaling,--time/--wait]` / `\![set,alpha,--time/--wait]` | duration 実値化に引数解釈が要る（転写は不透明のまま・duration 焼込だけ compile が name を覗く） |

## Desired Outcome

allowlist 各コマンドが compile で追加解釈され、A＝D 焼込補正／B＝barrier パラメータ焼込／C＝台本分割＋Barrier シーム＋オーケストレーター（kanade/sakura）再調停／D＝envelope duration 実値化へ正しく lowering される。**allowlist 外の compile 解釈は引き続き禁止**（dialogue-tags R4.3 が恒久の正本・汎用キャリアの不透明原則を侵食させない）。

## Approach

compile の汎用キャリアアームへ allowlist 判定を追加（純関数・全網羅檻）。C 群は dola の Barrier シームへ写像（動的制御は dola 外側＝settled 裁定）。段階導入可: A/B/D は compile 局所・C は台本分割の設計が要る（C だけ後続波でも良い）。

## Scope

- **In**: allowlist 8 コマンド族の compile 追加解釈・lowering・決定論檻（script 直入力→期待 cue/barrier/duration 列）。
- **Out**: allowlist 外の compile 解釈（恒久禁止）／各コマンドの**消費側**実装（該当演者の領分）／SSTP 経由の文脈依存挙動。

## Upstream / Downstream

- **Upstream**: `completed/areka-P0-sakura-dialogue-tags`（汎用キャリア＋R4.3 allowlist 契約の正本）／completed `cue-playback-duration`（絶対時刻台本・Barrier シーム・envelope duration）。
- **Downstream**: これらのコマンドを使う実ゴーストの適合／`areka-P0-choice-select-events`（`choicetimeout` の**ランタイム消費側**＝タイムアウト起点・OnChoiceTimeout 発火は W5 の領分・本 spec は compile 焼込のみ）。

## Constraints

- 正典は ukadoc。決定論檻必達・二重待ち禁止（タイミングは焼込絶対 start_time が唯一の権威）。
- 汎用キャリアのワイヤ形・消費側名前選別の規律（dialogue-tags R4.5/R8.7）は不変。

---

> **📌 2026-09-02 棚卸⑫**——`file:line` 主張なし（ukadoc 一次接地のみ）＝ドリフト該当なし。編集集合＝`areka-sakura/compile.rs`（allowlist 判定・lowering）・`dola/src/cue/`（C 群 Barrier）・`areka-kanade/`（C 群再調停）。**`compile.rs` を `text-decoration-canon` と共有**＝W13 と同居不可（段階 A/B/D は compile 局所・C は台本分割＝分割するなら A/B/D／C）。`\![set,balloontimeout]` は residue 項目 7 と対（COMPAT §8 で住み分け済み）。前提「これらを使うゴーストの適合」は未充足＝M2 ゲート据え置き。

---

> **📌 2026-10-01 `/kiro-discovery`（シェル内バルーン）からの注記**——新 spec `talk-fast-forward` が「クリックで進める働き」（areka 独自・利用者の 1 クリックで台詞の時計を次の `\x` か台詞の終わりまで早回し）を持つ。**`\_q`・`\![quicksection]`・`\![set,balloonwait]` は本 spec の担当のまま**で、進める働きとは別物（進めるのは利用者の操作、`\_q` と `balloonwait` は台本の指示）。両者が同じ台詞の時計を触るので、後から着地する側が「進めている間の `balloonwait` の倍率」「`\_q` の区間の中で進めること」を決定論テストで固定する。

## 2026-10-04 棚卸㉑で切った後の範囲

- 残した範囲: ⒜ A 群（`\![quicksection,…]`・`\![set,balloonwait,…]`）と B 群の `\![set,balloontimeout]` のコンパイル側。`\_q` を入れるかは議題のまま（入れるなら字句の直し＝`anchor-tag-canon` の後）。
- 規模: M（10〜14 タスク）。
- 移した先: `\![embed]` は新しい spec `sakura-embed-directive` へ。C 群の残り（`\![sound,wait]`・`\![wait,syncobject]`）と D 群（同期の `\![move]` の時間・`\![set,scaling]`・`\![set,alpha]` の `--time`／`--wait`）は、消費する者（音の再生・同期の物・時間つきの移動・拡大・透明度）が現れるまで roadmap の覚え書きへ戻す（本 spec では作らない）。

---

> **📌 2026-10-05 相互登記（`areka-P0-balloon-lifecycle-events` の要件の討議）**——**`\![set,balloontimeout,時間]` は本 spec の担当から外し、`balloon-lifecycle-events` が丸ごと持つ**（開発者裁定「並走の spec が触らないなら本 spec が担当すべき」）。正典は「時間切れはスクリプトの表示が終わってからカウント」「そのスクリプト中のみ有効」で、タグは汎用の `\!` の運び手で表示が終わる時刻までに必ず表示の側へ届くため、コンパイルの側の先読みは要らない（`choicetimeout` とは違い、区切りの値へ焼き込む必要が無い）。本 spec に残るのは A 群（`\![quicksection,…]`・`\![set,balloonwait,…]`）と `\_q`（議題）。網羅台帳の `balloontimeout` の行の持ち主は `balloon-lifecycle-events` が直す。

## 2026-10-10 `areka-P0-seriko-trigger-intervals` の完了時の申し送り

出どころは `completed/areka-P0-seriko-trigger-intervals/tasks.md` の Implementation Notes（9.2 の ③・検証の ⑷⑸）と同 spec の設計書（Revalidation Triggers）。

- **実機で見たこと（2026-10-10）**: 台本の `\_q…\_q` は効かない。挟んだ字も 1 字 50 ms のまま現れた。上の「棚卸㉓の再測定」に書いてあるとおりの今の姿（読み手に腕が無く素通し）で、新しい事実は無い。
- **口パクが、文字の現れる時刻の式を写して持つようになった**: `seriko-trigger-intervals` で、seriko は interval `talk,数値` のために「i 文字目が現れる時刻」を自分でも計算する（`crates/areka-seriko/src/talk.rs` の `TalkFeed`・`TalkEpoch`）。式は文字の層と同じで、入力は cue の時刻・再生時間・文字数だけ。**共有ではなく写し**で、文字の層の式を変えても赤になるテストは無い。
- **本 spec がすること**: 上の節は「倍率や瞬間表示を焼き込んだ再生時間が cue に入るので、文字の層に手は要らない」と書く。seriko の写しも同じ cue の再生時間から計算するので、**cue の再生時間を変えるだけなら `talk.rs` にも手は要らない見込み**。要るのは確かめ: `\_q` で再生時間 0 の字がまとめて届くと、1 回の刻みで区切りを 2 つ以上越える。この場面は判定の純粋な関数のテストだけが固定していて、配線を通したテストも実機の確かめも無い（`\_q` が未対応で踏めなかった）。本 spec の実機の確かめに「`talk,数値` の面で `\_q` を流し、口が最新の区切りで 1 回だけ動く」を 1 項目足す（検体は `crates/areka-seriko/tests/fixtures/trigger-intervals/` を使い回せる）。
- 文字が現れる時刻の式そのもの・起点の取り方に触ることになったら、`talk.rs` の写しも同じに変える。写しの見張りは新しい spec `seriko-talk-clock-fidelity` が持つ。

> **2026-10-28 `/kiro-discovery`（ノベルゲーム基盤）の申し送り**: `\![sound,wait]`（＝`\_V`）を消費する者は、新しい `sound-canon-tags`（ノベルゲーム基盤の段の先頭）が作る。範囲から外した理由「消費する者が現れるまで」は、その着地で解ける。

> **2026-11-19 `/kiro-discovery`**: D 群（時間つきの `\![move]`・`\![set,scaling]`・`\![set,alpha]`）は新しい spec `window-timed-directives` が引き取った（消費する者＝台本「席替え」）。網羅台帳で本 spec が持ち主のままの `\![set,alpha]`・`\![set,scaling]` の行は、同 spec の着手のときに付け替える。

> **2026-11-20 開発者との議論の決め**（全文は `doc/ideas/novel-decisions-2026-11-20.md`）: ⑴ `\_q` は優先度が高い。ノベルゲームを出す頃には動いているようにする（開発者「\_qは割と優先度高い」）。「いつか」の段から出す（段と列は次の棚卸で反映）。⑵ `\_q` は「さくらスクリプトそのものの再生方法の道具」で、既読スキップのためではない（開発者）。既読スキップは、命令で入切する状態になった。⑶ `talk-fast-forward` と同じ「既読スキップ基盤」の上の道具として、同じ時期に順に作る。

> **pasta の取り決め（取り決めの版 1）からの依頼 01「再生の制御」**（依頼書: https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/01-playback-control.md ・食い違えば pasta の `book/src/reference/baseware-contract.md` が正）: 正典の `\_q` を意味を変えずに受けること。文字の速さは SHIORI が正典の `\![set,balloonwait,倍率]` で表す（新しい命令は作らない）ので、`balloonwait` を受けること。`\![play,fastmode,0]` の置き場（最初の字より前）は `play` の命令の側（`talk-fast-forward`）の持ち物で、この spec には入れない。

## 2026-12-08 申し送り: pasta の用語の読み替え

この brief は、ノベルの働きを pasta の用語表（pasta の `.kiro/steering/novel-terms.md`）の言葉で書く。日付の付いた設計メモ（`doc/ideas/` の下）と `.kiro/steering/roadmap-history.md` は古い言葉のままなので、次の読み替えで読む。

- 早送り → **進める**（読み手が押して、今の 1 本の先へ進めること。`\![play,fastforward]` は「進める命令」。areka がバルーンのクリックで先へ進めるのも同じ働き。キーを押している間の送りは「キーを押している間だけ速く進める働き」と書く）
- 高速再生 → **既読スキップ**（`\![play,fastmode,1]`・`0` は「既読スキップモードの入切」。「スキップ」は単独で使わず、必ず「既読」を付ける）
- 並走・待たない印 → **パラレル**（パラレルの流れ・パラレルの区間。綴り `\![parallel]`・`\![parallel,1]`・`\![parallel,0]` は変わらない。spec のセッションを同時に走らせる意味の「並走」は別の語で、そのまま使う）
- オートの時間 → **クリック待ち時間**（「オート」は単独の名前にせず、クリック待ちモードの値〈オート・クリック〉としてだけ使う）
- セーブ・ロード → **保存・読込**（DLL や辞書を読むことは「読み込み」と書いて分ける）
- 物語（演じている中身） → **演劇**（`type,play` の入れ物の「劇」とは別）
- 名前の種類は 3 つ: モード（「〜モード」で値を渡し、続く）・命令（その場で 1 回）・ト書き（その 1 本に効く）。要件ではこの区別で名付ける。
- pasta の取り決めの章（`book/src/reference/baseware-contract.md`）の見出しが 2 つ変わる: 「続き・早送り・高速再生」→「続き・進める・既読スキップ」、「並走」→「パラレル」。見出しへ飛ぶリンクを足すときは新しいアンカー（`#続き進める既読スキップ`・`#パラレル`）を使う。

## 申し送り（text-reveal-fade より）

- `\_q` の区間の入りと出で `TextLayerState::set_instant_section` を立てて下ろすと、区間の字はフェードせず現れる時刻に不透明で出る。区間の外の長さ 0 の塊（瞬間に出る字）はフェードの対象のまま。口は text-reveal-fade が用意して試験済み。`\_q` の腕（`apply_cue`）から呼ぶ結線はこの spec の持ち分。
- 根拠は `.kiro/specs/completed/text-reveal-fade/design.md` の Revalidation Triggers。

## 申し送り（text-reveal-dance より）

- `TextLayerState::set_instant_section` の区間の字は、フェードに加えて字の動き（跳ねる・揺れる）もしない。現れる時刻に定位置へ不透明で出る。立てて下ろす使い方は変わらない。
- 根拠は `.kiro/specs/completed/text-reveal-dance/design.md` の Revalidation Triggers と `tasks.md` の Implementation Notes。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- 残っている範囲は 3 語＝`\_q`・`\![quicksection,…]`・`\![set,balloonwait,…]`。`balloontimeout`・`choicetimeout`・時間つきの `move`／`scaling`／`alpha` は着地済み、`\![embed]` は `sakura-embed-directive`、`\![sound,wait]` は `sound-canon-tags`、`\![wait,syncobject]` は持ち主を外す（台帳の後の 2 行の持ち主が今も本 spec＝着手のときに直す）。本文の 4 群 8 族の表と「着手ゲート」は古い。
- 前提の変化: 字句は `\_q` を裸の `_q` に切れている。`decode_bare` に腕を 1 本足せば読める。値の読み取りは `parse_choice_timeout` と同じ形の公開の関数にする。`TextLayerState::set_instant_section` はもう在り、呼び手だけが無い。時刻を進める腕が `window-timed-directives`（時間つきの指令・`WaitForRelease`）と `balloon-append-tags`（`\C`）で増えたので、暫定の設計の「時刻を進める腕は `Pace` に通す」の表を引き直す。
- 触るファイル: `crates/areka-sakura/src/{compile.rs 667, duration.rs 75, lib.rs}`・`crates/areka-parsers/src/sakura/{decode.rs 494, model.rs}`・`crates/areka-emo-text/src/`（`\_q` の区間の出入りを `apply_cue` で受ける所）・`crates/areka-runtime/src/consumer_ledger.rs`（462）と一致のテスト・台帳 `sakura-script.toml`・`doc/COMPAT_ARCHITECTURE.md` §8。
- 規模: 9〜13 タスク（暫定の設計の見立て）。分割なし。
- 先に要るもの: 無し。前の節の「`range-choice-tag` → `talk-fast-forward` の後」はファイルの順だけ。`talk-fast-forward` とはどちらが先でもよく、出し直しの印が使う「待ちを飛ばす口」（`Pace`）はこの spec が作る方が素直。`parallel-visual-script` は同じ `compile.rs` の走査を組み替えるので、あちらの設計が main に入った後に設計を書くと直しが少ない。
- 優先度の区分: A（2026-11-20 開発者「`\_q` は割と優先度高い」・pasta の依頼 01）。
- 要件定義のモデル: Opus。
- 先頭のタスクで測れるもの: `balloonwait` の端数の丸めと範囲の外の値（SSP の MCP・値が決まるだけで骨組みは変わらない）。
- 実機の確かめに残す 1 項目: `talk,数値` の面に `\_q` を流し、口が最新の区切りで 1 回だけ動くこと。

## 申し送り（`talk-flow-tags` より・2026-12-24）

- `\__w[時間]` は `talk-flow-tags` が持つ。仮の設計の問い「`\__w` を入れるか」は、これで閉じる。
- `Pace` を入れるときに、`\__w` の残りを `Pace::wait_ms` に、`\_s` の組の字の長さを `Pace::text_ms` に通す。後に着地した側がつなぐ。
- 出どころ: `talk-flow-tags/design.md`「ほかの spec との合わせ方」。

## 申し送り（`backlog-canon-store` より・2026-12-24）

- 全部が `\_q` の中だけの台本は、バックログに項目を作らない。この決まりは、`\_q` を働かせるこの spec が作る。`\_q` の範囲を受け口へ知らせる形もこの spec が決める。
- 速く進めるときも、残りの字の合図を飛ばさずに順に配る。飛ばすと、バックログの字が欠ける。
- 出どころ: `backlog-canon-store/design.md`「引き継ぎの約束」。
