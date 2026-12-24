# Brief: key-press-event

> 2026-11-20 `/kiro-discovery` で起票。出どころは、ノベル（演劇）の暫定の設計と検証（2026-11-19）で見つかった、正典の拾い残し。開発者は 2026-11-20 に、pasta の依頼書を待たずに起票する事を承認した（議題 10「OK」）。

## Problem

- **ゴーストの作者**: キーを押した時に SHIORI に届く正典のイベント `OnKeyPress` が、areka では届かない。キーで反応するゴースト（キーで話しかける・キーでメニューを開く）が、黙って動かない。
- **pasta のノベル（演劇）**: 設定の画面への入口に、キーボードが必須と決まっている（pasta の `novel-areka-contract` の決定「入口は 3 つ: 右クリック・常に出ているボタン・キーボード。キーボードも必須」）。受け口は、今の条件の属性で分ける（`＊OnKeyPress　＆＄ｒ０＝「…」`）。Alt+Enter も、ベースウェアが自分で窓の形を切り替えずに、`OnKeyPress` で送る、と決まっている。

## Current State

起票のときの実測（main `49b6f3ab5`）:

- `OnKeyPress` は未対応（網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の `OnKeyPress` の行・`absent`・持ち主なし）。運行の係（kanade）に、このイベントを送る所が無い（`crates/areka-kanade/src` を `OnKeyPress` で grep して 0 件）。
- キーの入力を受ける所は、wintf に在る（`crates/wintf/src/ecs/window_proc/keyboard.rs`）。areka の本体は、それを SHIORI へ運んでいない。
- **正典**（ukadoc を 2026-11-20 に引いた）: 「本体がアクティブな状態でキーが入力された際に発生。」（`https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnKeyPress`）
  - Reference0: 「入力されたキー。(キートップに書かれた文字)」
  - Reference1: 「入力されたキー。(Win32仮想キーコード)」
  - Reference2: 「※SSPのみ　キーの押しっぱなしカウント。」
  - Reference3: 「※SSPのみ　キーイベントが来たキャラクターウインドウID。」
  - Reference4: 「※SSPのみ　修飾キーがカンマ区切りで列挙される。例："ctrl,alt"」
- SHIORI へ送るイベントの名前は、許可した名前の表で縛っている（`crates/areka-kanade/src/schedule/events.rs` の `ALLOWED_EVENT_IDS`・「ukadoc の固定名だけ・各行に ukadoc の URL」）。`OnKeyPress` は ukadoc の固定名なので、表に 1 行足す形になる。
- マウスのイベントは、返事が無ければ次の段へ進む作りで送っている（`crates/areka-kanade/src/schedule/mouse_events.rs`）。キーにも、近い形が使える見込み。
- 暫定の設計の記録: `doc/ideas/novel-play-flow-provisional/provisional-design.md`（`OnKeyPress` の節）。**正式な設計ではない。**

## Desired Outcome

- ゴーストの窓がアクティブな時にキーを押すと、SHIORI に `OnKeyPress` が GET で届く。Reference は正典の並び。
- 返った台本は、ふつうの返事と同じに再生される。
- 文字を打つ所（入力ボックスなど）にキーを取られている間は、送らない。
- areka が自分で使うキー（今は在れば）と、SHIORI へ送るキーの線が、決まっている。Alt+Enter は、areka が自分で使わずに送る。

## Approach

- **areka の立場**（開発者 2026-11-20）: 「イベントを投げて、さくらスクリプトが返ってきたら、再生する」という仕組みを壊さない。キーを押した時に何をするかは、areka が決めない。イベントを投げ、SHIORI が返した台本を再生する。
- wintf のキーの入力を、マウスと同じ道（入力 → kanade → GET）で SHIORI へ運ぶ。値は、押された時点が分かるので、押し出す（「変わった時点が分かるならプッシュ」の決まり）。
- 意味は ukadoc から輸入する。Reference0 の綴り（Enter・矢印・ファンクションキーなど、キートップに字が無いキー）と、押しっぱなしの繰り返しは、ukadoc で読めないので、SSP の MCP で測ってから決める。

## Scope

- **In**: キーの入力を kanade へ運ぶ道・`OnKeyPress` の GET と Reference0〜4・許可した名前の表の 1 行・入力ボックスなどにキーを取られている間の扱い・網羅台帳の行と `doc/COMPAT_ARCHITECTURE.md` の行・決定論のテスト。
- **Out**: 舞台の窓（`shell-multi-compose`）でのキーの入口（舞台ができた時に、同じ道へつなぐ）・キーを押している間だけ速く進める働き（pasta の取り決めの「作らないもの」）・コントローラー・IME の入力の途中の字・`OnKeyPress` の兄弟のイベント（在れば、要件の段で ukadoc を引き直して決める）。

## Boundary Candidates

- キーの入力の受け口（`crates/wintf/src/ecs/window_proc/keyboard.rs` と、areka の入力の係）。
- kanade の伝言と予定（`crates/areka-kanade/src/msg.rs`・`schedule/`）。
- イベントの名前の表（`crates/areka-kanade/src/schedule/events.rs`）。

## Out of Boundary

- 入力ボックス・メニューのキーの扱いは変えない。
- マウスのイベントの段の列は変えない。

## Upstream / Downstream

- **Upstream**: 待つ物は無い。同じファイル（kanade の `msg.rs`・`schedule/`・入力の係）を触る spec と、同じウェーブに置かない。
- **Downstream**: pasta のノベルの設定の画面の入口（キーボード）・`shell-multi-compose`（舞台の窓のキーの入口・窓の形の切り替えを SHIORI へ任せる）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `inputbox-user-input`（文字を打つ所）・`mouse-hover-event`（同じ入力の係）・`sakura-raise-directive`（一緒に起票した正典の拾い残し）・`shell-multi-compose`。

## Constraints

- 区分 A（開発者が起票を承認した）。正典のイベントで、`play` の命令ではない（「`play` に関わる物は v0.3.0 より後」の対象外）。置く波は、棚卸で決める。
- 規模の見立て: S（4〜5 タスク）。Opus。
- 既定の動きを変えない（開発者 2026-11-20「ukadoc既存の動作に影響が出る決定は許容できない」）。`OnKeyPress` に答えないゴーストでは、何も起きない。
- 失敗を黙って捨てない。メッセージボックスは出さない。

> **pasta の取り決め（取り決めの版 1）からの依頼 06「正典の拾い残し」**（依頼書: https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/06-canon-leftovers.md ・食い違えば pasta の `book/src/reference/baseware-contract.md` が正・0.7.0 に要る・フェーズ 1）: キーが押されたら正典の `OnKeyPress` を送る。Alt+Enter も areka が自分で切り替えずに送る。ただし、ウィンドウモードの全画面から窓へ戻るために areka が自分で使うキーを持つなら、そのキーは送る決まりの例外にする（どのキーかは `fullscreen-consent` と合わせて決める）。右クリックのメニューは差し替えず、いつものメニュー（終了・ゴーストの切り替え）のままにする。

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

## 2026-12-20 棚卸59の再測定（main 7cbe977fa）

- 前提の変化: `OnKeyPress` は今も 0 件・網羅台帳は `absent`。kanade には、許す名前の表にあるイベントを Reference の並びつきで送る入口 `KanadeMsg::RaiseEvent` が在り、返った台本も普通の返事と同じに再生する（近道の `raise_reset_window_pos` と投げ込みが使う）。キーもこの入口で送れば、kanade で触るのは `schedule/events.rs` の許す名前の 1 行だけ＝`msg.rs`・`actor.rs`・`schedule/{mod,steady}.rs` に触らずに済む。この形を推す。
- 受け口の今: 押下は wintf が窓に差した `OnKeyDown` へ `KeyDown`（仮想キー・Ctrl／Shift／Alt・繰り返しの有無）で渡す。受け手は窓 1 つに 1 つで、今は位置初期化の近道（`crates/areka/src/menu/shortcut.rs`・Ctrl＋Shift＋F12／F10）。近道に当たらない押下をその後ろで送る。窓からスコープを引く `seat_scope` と、メニューが開いている間の見分け（`hold::is_held`）も同じファイルに在る。
- 足りないもの: Reference0（キートップの字）は仮想キーから OS の鍵盤の配置で引く。Reference2（押しっぱなしの回数）は `KeyDown` が有無しか持たない（`lParam` の下位 16 ビットを読んでいない）。
- 触るファイル: `crates/wintf/src/ecs/window_proc/keyboard.rs`（224）・`crates/wintf/src/ecs/window/components.rs`（397・`KeyDown` に回数を足す）・`crates/areka/src/menu/shortcut.rs`（111）と組み立ての新しいファイル・`crates/tool-bindings/src/areka.txt` と `crates/areka/src/bindings.rs`（字を引く API）・kanade の `schedule/events.rs`（1,000）・兄弟のテスト・網羅台帳 `shiori.toml`・`doc/COMPAT_ARCHITECTURE.md` §8。依存の足し外しは無い。
- v0.4.0 の残りと並べるときの約束: 字を引く API は本体の束縛に足し、`tool-bindings/src/wintf.txt` と wintf の `bindings.rs` に触らない（`window-snap-other-windows` が触る）。kanade は `RaiseEvent` を使い、`steady.rs` などに触らない（`parallel-visual-script` が触る）。`parallel-visual-script` が `schedule/events.rs` に触ると決めたら重なる。
- 規模: 5〜7 タスク（SSP の測り 1・字と回数 1〜2・送る道 1〜2・許す名前とテスト 1・台帳 1）。分割の案: なし。
- 先に要るもの: 無い。areka が自分で使うキー（全画面から窓へ戻すキー）の例外は `fullscreen-consent` と合わせて決める。
- 優先度の区分: A（開発者が起票を承認・pasta の依頼 06）。要件定義のモデル: Opus（近道と `RaiseEvent` が先例）。
- 同じウェーブに置かない相手: `events.rs` の表を触る起票（`inputbox-user-input`・`update-check-options` など）・`fullscreen-consent`。
- 見つけた穴・古くなった記述: ⑴ `schedule/events.rs` はちょうど 1,000 行で、1 行も足せない。先に一部を別のファイルへ移す。⑵ Current State の「areka の本体は運んでいない」は今も当たるが、受け口と近道が在ることが抜けている。⑶ 押しっぱなしの間、返事のたびに今の台詞が置き換わる。SSP の繰り返しの送り方と合わせて要件で決める。

## 申し送り（`sakura-time-critical` より・2026-12-24）

- `OnKeyPress` は、`\t` の区間の間も止めない。
- 出どころ: `sakura-time-critical/requirements.md`「Boundary Context」。
