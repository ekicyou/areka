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

## 2026-12-08 棚卸52の再測定（main 899249f7）
- 前提の変化: 起票の後で初めての測り直し。`OnKeyPress` は今も kanade に 0 件・網羅台帳は `absent`。キーの押下は wintf が窓に差した `OnKeyDown` の関数へ渡す形がもう在り（`crates/wintf/src/ecs/window_proc/keyboard.rs`・`KeyDown`＝仮想キー・Ctrl／Shift／Alt・繰り返しの有無）、areka はそれを位置初期化の近道（`crates/areka/src/menu/shortcut.rs`・Ctrl＋Shift＋F12／F10）にだけ使う。窓 1 つに受け手は 1 つなので、送る道は近道の受け手の後ろにつなぐ。`sakura-raise-directive`（着地）は台本からの名前つきのイベントの道で、キーの道とは別。
- 足りないもの: Reference0（キートップの字）は仮想キーから OS の鍵盤の配置で引く必要があり、`KeyDown` に字が無い。Reference2（押しっぱなしの回数）も `KeyDown` は有無だけ（`lParam` の下位 16 ビットを読んでいない）。
- 触るファイル: `crates/wintf/src/ecs/window_proc/keyboard.rs`（220）と `crates/wintf/src/ecs/window/components.rs`（`KeyDown` に字と回数を足す＝どちらも `windows` を使うファイル）・`crates/areka/src/menu/shortcut.rs`（102・近道に当たらない押下を送る）・kanade の `msg.rs`（675・キーの伝言）・`actor.rs`（伝言を状態機械の入力へ写す腕）・`schedule/mod.rs` と `steady.rs`（受ける段）・`schedule/events.rs`（986・許す名前の 1 行と組み立て＝組み立ては上限の手前なので別のファイルへ）・兄弟のテスト・網羅台帳 `shiori.toml`・`doc/COMPAT_ARCHITECTURE.md` §8。
- 規模: 5〜7 タスク（SSP の測り 1・字と回数 1・送る道 1〜2・kanade 1・台帳とテスト 1〜2）。
- 先に要るもの: 働きの上では無い（先頭）。areka が自分で使うキー（全画面から窓へ戻すキー）の例外は `fullscreen-consent` と合わせて決める。
- 優先度の区分: A（開発者が起票を承認・pasta の依頼 06）。
- 要件定義のモデル: Opus（先例＝マウスのイベントの道）。
- 分割の案: なし。
- 同じウェーブに置かない相手: `mouse-hover-event`（`msg.rs`・`events.rs`）・`events.rs` の表を触る起票（`inputbox-user-input` など）・`fullscreen-consent`（キーの例外）。
- v0.2.0 の間の割り込み: 不可。自然な作りで `windows` を使うファイル（`keyboard.rs`・`components.rs`）を触り、OS の鍵盤の配置を引くので `windows` を新しく使う。さらに kanade の `actor.rs` は `idle-talk-growth` の直しの見込みの場所。`windows-rs-migration` の後に置く。
- 古くなった記述: Current State の「wintf にキーの入力を受ける所が在る・areka は運んでいない」は今も当たるが、受け手の口（`OnKeyDown`）と areka の近道の受け手が在ることが抜けている（上の前提の変化）。
