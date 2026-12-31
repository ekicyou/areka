# Brief: mouse-gesture-event

> 2026-12-31 `/kiro-discovery` で起票。ゴースト「梵鐘2.0/MMOBPG」（https://github.com/ponapalt/bonsyou ）の辞書とシェルを areka と突き合わせ、担当の無いものから起票した 3 本の 2 本目。開発者が 3 本の起票を承認した。

## Problem

- **利用者**: 「梵鐘2.0」の鐘を、右ボタンを押したまま左右に振って撞けない。作者が勧める 2 つの撞き方の 1 つで、areka では右ボタンを離すとメニューが開くだけになる。
- **ゴーストの作者**: 右ドラッグの方向に反応する辞書を書いても、areka では 1 度も呼ばれない。

「梵鐘2.0」は、`OnMouseGesture` の Reference5 を順にためておき、`end` が来たときに最初の 2 つが「右→左」か「左→右」なら鐘を鳴らす（`ghost/master/yaya_all.txt`）。方向は部分一致で見るので、`right_up` なども「右」に数える。

## Current State

起票のときの実測（main `fcbdb80a9`）:

- `OnMouseGesture` は `crates/` に 0 件。網羅台帳は `absent`・担当なし・優先度 A12。
- 完了 `mouse-click-wheel-events` は、このイベントとタッチパネルの代わりの `OnMouseWheel` を範囲の外にした。
- wintf のドラッグ（`crates/wintf/src/ecs/drag/`）の設定 `DragConfig` にある欄は `left_button` だけで、右ボタンとホイールのドラッグは無い。捕捉の後始末は `capture_guard.rs` に在る。
- 右クリックのメニューは、右ボタンを離したときに開く（`crates/areka/src/menu/trigger.rs` の `handle_release`）。右ボタンを押したまま動かしたかは見ていない。
- 右ダブルクリックは、メニューを出すなら捨て、`popupmenu.visible` が 0 のときだけ送る決まり（`crates/areka-input/src/lib.rs` の `PendingDoubleClick`）。

正典（ukadoc を 2026-12-31 に引いた・https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnMouseGesture ・要旨）:

- 右ドラッグかホイールのドラッグで起きる。
- Reference0＝スコープ、1＝カーソルの x と y（バイト値 1 区切り）、2＝当たり判定の名前、3＝ドラッグを始めた x と y、4＝始めた当たり判定の名前、5＝方向、6＝角度（右が 0 度・反時計回りに 360 度）。
- 方向は 8 つ（`left_up`・`up`・`right_up`・`left`・`right`・`left_down`・`down`・`right_down`）と、`circle.cw`・`circle.ccw`・`end`（右ボタンを離した）。
- タッチパネルの環境で、方向が `up`・`down` のものに SHIORI が 204 を返したら、代わりに `OnMouseWheel` が起きる（SSP 2.3.53 以降）。

正典に書かれていないこと: 方向を決めるまでの移動量、同じ方向に動き続けたときに繰り返し送るか、円と見なす条件、ドラッグの後にメニューを出すか。

## Desired Outcome

- 「梵鐘2.0」で、右ボタンを押したまま左右に振って離すと鐘が撞かれ、メニューは開かない。途中でカーソルが窓の外に出てもよい。
- 動かさずに右クリックしたときは、今までどおりメニューが開く。
- 方向・円・`end` が正典の Reference で届く。

## Approach

提案（未決）:

- 先に SSP で測り、正典に無い 4 点（上の「正典に書かれていないこと」）を決める。
- 位置と時刻の並びから方向・円・終わりを答える判定は純粋な関数にし、OS の入力を使わずにテストする。
- 右ボタンのドラッグは wintf が知らせる。左ドラッグ（窓の移動）の状態とは分けて持つ。
- メニューを開くかは、今と同じくメニュー側の `handle_release` で決める。ドラッグだった解放では開かない。

採らなかった案: 左ドラッグの状態機械に右ボタンを混ぜる。左は窓を動かす操作で、始まりの決まりも終わりの決まりも違う。

## Scope

- **In**: 右ドラッグとホイールドラッグからの `OnMouseGesture`・8 方向と円 2 つと `end`・角度・窓の外へ出たときの捕捉・捕捉を失ったときの片付け・メニューとの分かれ道・送ってよいイベントの表・網羅台帳の行・決定論のテスト・「梵鐘2.0」での実機の確かめ。
- **Out**: バルーンの上での右ドラッグ。左ドラッグ（完了 `areka-P0-mouse-drag-events`）。`OnMouseDown`・`OnMouseMultipleClick`・`OnMouseDoubleClickEx`。

## Boundary Candidates

- wintf の右ボタン・ホイールボタンのドラッグと捕捉。
- 方向を答える純粋な関数（`areka-input`）。
- メニューを開くかの判定。

## Out of Boundary

- 右ダブルクリックを送る・捨てるの決まりは変えない。

## Upstream / Downstream

- **Upstream**: なし。撞いた後に音が鳴り撞木が動くのは `sound-canon-tags`・`seriko-script-triggers` の仕事で、このイベントは単独で確かめられる。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**:
  - `link-context-copy`: バルーンのリンクの右クリックで小さなメニューを出す。右ボタンを離したときの扱いが重なるので、同じウェーブに置かない。
  - `popup-menu-shell-look`: 同じメニューを触る。`trigger.rs` の重なりを着手の前に確かめる。
  - `events_allowed.rs` に行を足す spec（`minute-hour-events`・`os-state-events`・`dressup-change-events` ほか）とは、表の末尾がぶつかる。

## Constraints

- 区分 C（ukadoc の拾い残し）・版に縛らない。
- 規模の見立て: M（10〜15 タスク）。要件定義は Opus。
- SSP で測る前に開発者の許しを得る。
- `crates/areka-kanade/src/schedule/events.rs` は 815 行。Rust のファイルは 1,000 行まで。

## 要件の段で決めること（議題の候補）

1. ドラッグの後にメニューを開くか。推奨は、方向を 1 度でも送ったら開かない。SHIORI の答え（204 か台本か）では分けない。
2. 方向を決める移動量と、同じ方向を繰り返し送るか。SSP の測りに合わせる。「梵鐘2.0」は最初の 2 つの方向だけを見るので、同じ方向を繰り返すと撞けない。
3. 台詞の再生中に届いたジェスチャの扱い。推奨は、ほかのマウスのイベントと同じにする。
4. タッチパネルの代わりの `OnMouseWheel` をこの spec に入れるか。推奨は入れない（タッチの入力そのものが未対応で、確かめる機械も要る）。

## 申し送り（`link-context-copy` より・2027-01-01）

- 右ボタンを離したときの分かれ道は、リンクの判定がメニューの引き金より先に在る。キャラクターは `crates/areka/src/menu/mod.rs` の `on_char_release`、普通のバルーンは同じファイルの `on_balloon_release` が、`areka-input` の `take_link_release` を呼び、答えがリンクなら `handle_release` へ進まない。
- 箱のリンク（キャラクターの窓の中に在る）で右ボタンを押してからドラッグしたとき、方向を知らせるか、離したときにどちらのメニューも出さないかは、要件の段の議題になる。
