# Brief: ghost-fmo

> 2026-12-23 に `ghost-communicate` の要件の話し合いで切り出した。開発者が、FMO を別の spec に分けることと、クローディアから話しかける実機の確かめをここへ移すことを承認した。

## Problem

- **利用者**: areka に 2 体を並べ、クローディア（検体 `claudia`）のメニューから「他のゴーストと話す」を選んでも、「誰もいませんわね。」と答えて会話が始まらない見込み。`ghost-communicate` が `otherghostname` を送るようになっても変わらない。
- **ゴーストの作者**: YAYA の標準のシステム辞書は、話しかける相手を FMO（起動中のゴーストの一覧を置く、アプリの間の共有メモリ）から選ぶ。areka は FMO を作っていないので、この辞書を使うゴーストは自分から話しかけられない。
- **外のアプリ**: FMO で起動中のゴーストを探すアプリから、areka のゴーストが見えない。

## Current State

2026-12-23 に `main` `e501787` を読んだ。Windows でも SSP でも動かしていない。

- `crates/` に FMO を読み書きする行は無い。起動オプション `--fmo-name` は「受け取るが対応しない」（`crates/areka/src/cli/parse.rs:99`）。
- 網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の `spec_fmo_mutex` の 6 行は `absent`・持ち主なし（優先度 D3）。
- クローディアの辞書（`dic/system/yaya_base/optional.dic` の `SHIORI3FW.RefreshFMOTable`）の動き:
  - `READFMO` で `Sakura` という名前の FMO を読み、`hwnd`・`name`・`keroname`・`path`・`kerohwnd`・`ghostpath` を取り出す。
  - `hwnd` が `SHIORI3FW.HWnd[0]`（自分の本体側の窓の番号）と同じ行を除き、残りの `name` から相手を選ぶ。
  - `SHIORI3FW.HWnd` の初期値は 0 で、`shiori3.dic` が [NOTIFY] `hwnd` で受けた値を入れると読める。
- **areka は `hwnd` の通知も送っていない**（台帳の `hwnd` の行を参照）。FMO だけを作ると、辞書は自分の行を除けず、自分自身を相手に選びうる。

正典（ukadoc を 2026-12-23 に引いた）:

- [FMO](https://ukatech.shillest.net/ukadoc-spec/spec_fmo_mutex.html#fmo): 「すべてのベースウェアは起動中に名前つきファイルマッピングオブジェクト(FMO)を保持しています。」
  - 名前と文字コード: `Sakura`（OS 依存、日本語 OS では Shift JIS）と `SakuraUnicode`（UTF-8 固定）。
  - 先頭の 4 バイトは大きさで、64KB（`0x00010000`）固定。
  - 本体は「(32 バイトの識別 ID).(キー名)[バイト値 1]値[CR+LF]」の並びで、バイト値 0 で終わる。
  - 大きさを超えそうなときは、1 組分を丸ごと書かないのが望ましい。
  - キー: `path`・`hwnd`・`name`・`keroname`・`sakura.surface`・`kero.surface` と、SSP の拡張の `kerohwnd`・`hwndlist`・`ghostpath`・`fullname`・`modulestate`。
- [FMO 用 Mutex](https://ukatech.shillest.net/ukadoc-spec/spec_fmo_mutex.html#fmo-mutex): FMO の名前に `FMO` を付けた名前（`SakuraFMO`・`SakuraUnicodeFMO`）。読み書きの前に所有権を取る。
- [`hwnd`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#hwnd)［NOTIFY］: Reference0＝ゴーストの窓の番号、Reference1＝バルーンの窓の番号。どちらもバイト値 1 区切りで各スコープ。

## Desired Outcome

- areka が動いている間、起動中のゴーストの一覧が、正典の形で `Sakura` と `SakuraUnicode` の FMO に載る。
- 各ゴーストの SHIORI に、自分の窓の番号が `hwnd` で届く。
- クローディアともう 1 体を areka に出し、クローディアのメニューの「他のゴーストと話す」から会話が往復することを、実機で確かめる（`ghost-communicate` の brief から移した確かめ）。
- SSP と areka を同時に動かしても、どちらの一覧も壊れない。

## Approach

提案（未決）:

- 顔ぶれの変化は、`ghost-communicate` が作る「顔ぶれが変わった」の口で受ける。`otherghostname` と FMO で一覧が食い違わないようにする。
- 書く内容の組み立ては、Windows の API を呼ばない純粋な関数に分け、決定論のテストで確かめる。

採らなかった分け方: `hwnd` の通知を別の spec にする。`hwnd` が無いと、辞書は一覧から自分を除けず、この spec の確かめが通らない。

## Scope

- **In**: FMO と FMO 用 Mutex の作成・書き込み・片付け。`hwnd` の通知。顔ぶれ・名前・サーフェス・窓の番号が変わったときの書き直し。決定論のテスト。クローディアから話しかける実機の確かめ。網羅台帳の `spec_fmo_mutex` と `hwnd` の行。
- **Out**: SSP のゴーストや外のアプリからの SSTP・DirectSSTP の受け取り（`sstp-receive` が分けて起票する候補に置いている）。

## Boundary Candidates

- FMO の中身の組み立て（純粋な関数）。
- 共有メモリと Mutex の読み書き（Windows の API）。
- `hwnd` の通知（kanade と areka-session）。

## Upstream / Downstream

- **Upstream**: `ghost-communicate`（会話の往復と、顔ぶれの変化の口）。
- **Downstream**: DirectSSTP（送り手が FMO の `hwnd` から宛先を選ぶ）。

## Existing Spec Touchpoints

- **Adjacent**: `double-boot-guard`（起動中かどうかを名前つきの物で見分ける所が近い）。`sstp-receive`。kanade の `schedule/` に触る spec とは同じウェーブに置かない。

## Constraints

- 区分 C（ukadoc の拾い残し）・版に縛らない。
- 規模の見立て: M。要件の段で測り直す。
- 名前つきの共有メモリは同じ PC の全部のアプリから見える。ゴーストの置き場所のフルパスを `ghostpath` に載せることを、要件の段で確かめる。

## 要件の段で決めること（議題の候補）

1. SSP と areka を同時に動かすとき、同じ名前の FMO を分け合うか。分け合うなら、相手の書いた行を消さない書き方が要る。SSP で測る。
2. FMO に areka のゴーストが載ると、SSP のゴーストが areka のゴーストを相手に選べるようになる。areka は SSTP を受けないので、その話しかけは届かない。載せる前に受け口を待つか。
3. `--fmo-name` に対応するか。
4. サーフェスの番号を、変わるたびに書くか。
5. ベースウェアが起動中であることを示す Mutex（SSP は `ssp`、materia と CROW は `sakura`）を作るか。

## 申し送り（`double-boot-guard` より・2027-01-02・着地）

- **変わった事実**: 見張りは `crates/areka/src/boot_handoff/` に在る。起動の入口は `enter`、終わりは `ProcessHold`（`hold.rs`）の `let_go` と `keep_until_exit`。告知の画面を出す前には `let_go` が見張りを放す。
- **変わった事実**: `crates/tool-bindings/src/areka-session.txt` に `CreateMutexW`・`WaitForSingleObject` などが入った（`CloseHandle` は無い）。足りない分だけを足し、束縛を作り直す。
- **見直しが要る論点**: 設計のとおり、FMO は見張りを取った後に始める。FMO の終わりの待ちを置く所は、`let_go` と `keep_until_exit` の両方になる。
- **参照先**: `completed/double-boot-guard/design.md`の「Revalidation Triggers」。

## 申し送り（`makoto-dll-host` より・2027-01-02・着地）

- **変わった事実**: MAKOTO の鎖 `MakotoHost` が着地した。席のゴーストからは `GhostRuntime::makoto()` で取れる（DLL が 0 本でも在る）。`running(side)` はまだ無い。
- **この spec がすること**: 後に着地する側なので、`MakotoHost::running(side)` を足し、`modulestate` の `shiori:running` の後に `makoto-ghost:running`・`makoto-shell:running` を入れる。
- **見直しが要る論点**: OS の終了では、MAKOTO の降ろしを `SessionEndDone::done`（`crates/areka-session/src/session_end.rs`）で待つ。FMO の片付けは、その前に置く。
- **参照先**: `completed/makoto-dll-host/design.md` の「ほかの spec との順」。
