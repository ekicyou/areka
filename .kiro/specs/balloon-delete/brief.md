# Brief: balloon-delete

> 起票: 2026-12-23。`shell-companion-balloon` の要件 10（バルーンの削除）を、この spec に分けた。開発者の決め（2026-12-23・「バルーンの削除を別の spec に分け、「行えなかった」の知らせはダイアログで出してよいですか？」への答え）: **「分けてダイアログも可」**。
> その前に、開発者は「申し送り先のない申し送りをしようとしていないか？申し送り先が無ければこのスペックで引き受けよ」と決めている。この brief は、分ける前に書いた受け入れ基準・設計・検証の指摘を、失わないように全部写したものである。
> コードは `main` `e501787` の上のブランチを Linux で読んだだけで、組み立て・テスト・測定はしていない。行番号は着手時に引き直す。台帳（`roadmap.md`）への登記は、この段では行っていない。

## Problem

- **利用者**: 使わないバルーンを areka から消せない。フォルダを自分で探して消すしかなく、ゴーストやシェルが標準にしているバルーンを、知らずに消してしまう。
- **ゴーストとシェルの作者**: ukadoc は、標準か推奨に指定したバルーンを消そうとすると警告が出ると書く。areka には消す操作が無いので、その警告も出ない。

## 正典（2026-12-23 に ukadoc の MCP で読んだ）

| 項目 | 定め | URL |
|---|---|---|
| 削除の警告 | 「単に一部バルーンの削除を抑制したいだけなら、「標準」指定でも警告は出る。」 | [標準と推奨の使い分け](https://ukatech.shillest.net/ukadoc-spec/descript_ghost.html#caption_recommended) |
| 削除の働き（SSP のヘルプ） | 「選んだ項目をアンインストールします。ファイルはごみ箱に移ります。」「使っている項目は削除できません。」「ゴーストが専用または標準に指定しているバルーンを削除しようとすると、確認が出ます。」 | [エクスプローラのメニュー](https://ukatech.shillest.net/ukadoc-ssp/functions/explorer/menu/) |
| シェルの標準バルーン | シェルの `descript.txt` の `balloon`・`default.balloon.path` も標準の指定 | [シェルの balloon](https://ukatech.shillest.net/ukadoc-spec/descript_shell.html#balloon) |
| 同梱 | 「ゴーストやシェルに紐づくバルーンとして設定されるのは最初の1個だけである。」 | [同時インストール](https://ukatech.shillest.net/ukadoc-spec/descript_install.html#introduction_install_multi) |

書かれていないこと: 指定の無いバルーンでも尋ねるか、シェルの標準と同梱も警告の対象か、消せない場所の細かい決まり。

## Current State

- バルーンを消す操作も、ファイルをごみ箱へ移すコードも無い。`areka` の束縛（`crates/tool-bindings/src/areka.txt`）には `CoCreateInstance` と `IShellItem` が在り、STA の初期化は `crates/areka-session/src/readme/os_port.rs` の `init_com_for_shell` に在る。
- 使えるバルーンの一覧は `balloons_for`（`crates/areka-ghost/src/catalog_roots.rs`）。エイリアス → ゴーストの中 → 根の順に並べる。ゴースト自身がエイリアスのときも、その中の `balloon\` を載せる。
- 場所の比べ `same_root` は綴りだけを見て、実体を見ない。実体は同じファイルの `real_dir`（`canonicalize`・今は私有）で引ける。
- 更新中かの印（`BusyMarks` の語 `BUSY_UPDATE`）を見るのは、ゴーストの切り替えの入口の手の要求と、シェル・バルーンの切り替えだけである。`accept_switch` と `start_call` は見ない。この印に相乗りしても、削除の間を守れない。
- 尋ねる画面は `crates/areka-session/src/alert.rs` に在る。

## Desired Outcome

- 右クリックメニューからバルーンを選んで消せる。ファイルはごみ箱へ移り、元の場所へ戻せる。
- 推奨・標準・同梱に指定しているゴーストとシェルがあれば、名前を挙げて警告する。
- 作者の作業フォルダと、使用中のバルーンと、戻せない形での削除は、起こらない。

## 決まっていること（開発者が 2026-12-23 に承認）

番号は `shell-companion-balloon` の話し合いのもの。

| # | 決めること | 答え | 理由と採らなかった案 |
|---|---|---|---|
| A1 | ダイアログと「メッセージボックスは出さない」決まり（`roadmap.md` の「生きている決まり」7） | 操作の前に尋ねる画面も、**行えなかった知らせも、ダイアログで出してよい**（開発者 2026-12-23「分けてダイアログも可」） | 決まり 7 の例外。採らなかった案は、WinUI の窓（Windows App Runtime が無いと出ない）と、ゴーストの台詞の選択肢（定まったイベントが無く、台本で偽物を作れる） |
| A5 | 画面を出せないとき・抑えているとき | 削除しない | 消すことは、同意が無ければ行わない |
| A6 | 指定の無いバルーンでも尋ねるか | 必ず尋ねる | メニューは 1 回押すだけで進むので、押し間違いを止める。採らなかった案は、SSP のヘルプのとおり指定のあるものだけ尋ねること |
| A7 | 既定のバルーンと同梱のもの | 既定（`areka-balloon`）は消せない。`areka.exe` の隣のものは、利用者ごとの置き場を使っているときは消せない | 既定は最後の手段で使う。隣は winget などが管理し、上げ直すと戻る。areka は更新のときも隣へ直接書かない |
| A8 | ゴーストの中のバルーン | 消せる。ただし、置き場の `ghost\` にあるゴーストだけ（検証の指摘 1 で絞った） | 同梱のバルーンはゴーストの中に入るので、消せないと片付かない。採らなかった案は、根の `balloon/` だけにすること |

## 受け入れ基準（要件の土台）

`shell-companion-balloon` の要件 10 を、検証の指摘で直した後の形。要件を書くときは、この spec の番号を付け直す。

1. The areka shall 右クリックメニューに、今のゴーストが使えるバルーンの一覧を「バルーンを削除」として出し、選んだものを削除する。
2. The areka shall 次のバルーンを選べないようにする。
   - どれかの席が使っているもの。
   - エイリアスの先のフォルダ。
   - 既定のバルーン（`areka-balloon`）。
   - `--ghost` でその起動だけ足した置き場のもの。
   - 利用者ごとの置き場を使っているときの `areka.exe` の隣のもの（隣のゴーストの中のものを含む）。
   - エイリアスのゴーストの中と、置き場の `ghost\` の外にあるゴーストの中のもの。
   - フォルダか、置き場からそこまでの途中が、別の場所への接続点（ジャンクションなど）であるもの。
   - 場所と使用中の比べは、接続点をたどった実体のパスで行う。実体を確かめられないものも選べないようにする。
3. The areka shall ゴーストの中の `balloon/` のバルーンも、2 に当たらなければ削除できるようにする。
4. When 削除が選ばれたとき, the areka shall 消してよいかを「はい」「いいえ」で必ず尋ねる。
5. When 消そうとするバルーンを、インストール済みのゴーストかシェルが推奨・標準・同梱の最初の 1 個のどれかで指しているとき, the areka shall 4 の画面を警告にし、指しているゴーストとシェルの名前を挙げる（5 つまで。残りは数）。
6. The areka shall 5 の「指している」を、そのゴーストの一覧で指定を引いた結果が、消そうとするフォルダと同じ場所であることで判定する。
7. When 「はい」が選ばれたとき, the areka shall 消せる状態かを確かめ直し、バルーンのフォルダをごみ箱へ移す。ごみ箱へ移せないと分かったとき（ごみ箱の無いドライブ・「ごみ箱に入れない」設定・容量を超える大きさなど）は、消さずにやめ、8 の扱いにする。
8. If 削除できなかったとき, then the areka shall 残っているフォルダをそのまま使えるようにし、理由をログに残し、利用者に知らせる。
9. The areka shall 削除の間（7 の確かめ直しから終わりまで）、バルーンとシェルの切り替え・ゴーストの切り替えと読み直し・設定のリセット・ゴーストの呼び出し・インストール・更新を始めない。読み直しは、SHIORI へ何かを送る前に断る。落ちたゴーストを既定のゴーストへ戻すことだけは止めず、消している途中のバルーンを選ばないようにする。
10. If 7 の確かめ直しのときに、9 に挙げた作業のどれかが進んでいるとき, then the areka shall 削除をやめ、利用者に知らせる。
11. When 削除が済んだとき, the areka shall 前回のバルーンとシェルの履歴の記憶を書き換えない。ごみ箱から戻せば、また使う。
12. While 読み取りだけの起動か、告知を抑える設定（`AREKA_NO_ALERT` と有界の自動終了）の起動の間, the areka shall バルーンを削除しない。
13. The areka shall 削除の結果（バルーンのフォルダ、指していたゴーストとシェルの数、成否）をログに 1 件残す。
14. The areka の対応表（`doc/compat-architecture.md` §8） shall 2〜8 のうち ukadoc に書かれていないことを areka がどう決めたかと、ダイアログを使う範囲を記録する。
15. The areka の利用者向けの説明（`dist/README.txt`。マニュアルへ移っていればその章） shall バルーンの消し方と消せないバルーン、ごみ箱から戻せることを書く。
16. The areka の作者向けの説明（`doc/freeshell.md`） shall 推奨と標準のどちらの指定でも、削除のときに警告が出ることを書く。
17. The areka のテスト shall 消せないバルーンの種類、警告に挙げる指定元、消す直前の確かめ直し、失敗のときに元のまま使えることを、ごみ箱の代わりの偽の口で確かめる。どのテストも SSP とネットワークを使わない。

## 検証で見つかった重大な指摘（3 件・設計に必ず入れる）

出どころは `.kiro/specs/shell-companion-balloon/design-validation.md`（2026-12-23・範囲を足した後の版）。**この 3 件を直す前に、削除の実装を始めない。**

| # | 指摘 | 直し方 | 要る決定論のテスト |
|---|---|---|---|
| 1 | エイリアスのゴーストか、引数で渡した根の外のゴーストを使うと、作者の作業フォルダのバルーンを消せる。`same_root` は実体を見ないので、途中のジャンクションも通る | 「消せないものを挙げる」のでなく「消してよい場所を確かめる」判定にする。実体のパスで比べ、渡す直前にも背景のスレッドで確かめる | エイリアスのゴーストの中・引数のゴーストの中・途中がジャンクションの 3 つを断る |
| 2 | ごみ箱へ移せないときの守りが、確かめていない旗だけに頼っている | `IFileOperationProgressSink` の `PreDeleteItem` で、消える前に止める。頼れないと分かったら断る。黙って完全に消える形では出さない | 受け手の判定（旗の有無 → 続ける／止める）を、OS を呼ばずに確かめる |
| 3 | 削除の間の断りに、入口を通らない道が 2 つ残る。`start_shiori` は `OnDestroy` を送ってから `accept_switch` へ進む。`fall_back_seat` → `switch_to_default` → `boot_into` はどの入口も通らない | 読み直しは `overlap_or_context` で、`OnDestroy` より前に断る。戻しは止めず、消している途中のフォルダを候補から外す | 削除の間の `\![reload,shiori]` で `OnDestroy` が 0 件。削除の間に落ちたゴーストの戻しが、消している途中のバルーンを選ばない |

軽い指摘のうち、削除に掛かるもの:

- 背景のスレッドの答えは、`wintf` の `waking_channel` で返す。ふつうの線では、画面が静かなときに答えを取り出す巡が来ない。
- 抑止は `alert::suppressed` でなく `alerts_suppressed` で見る。既定のボタンは「いいえ」（`nDefaultButton` に `IDNO`）。
- テストで本物の画面を出さない（`AskDesk` の画面を出す口を差し替える）。
- `areka.exe` の隣のゴーストの中のバルーンは、`plan_copy` のバルーンの判定に掛からない。ゴーストのフォルダにも `StoreKind::Ghost` で同じ判定を掛ける。写しに失敗して隣のゴーストで動いているときに当たる。
- 中に在るリンクの先まで消えないかを、測定に足す。

## 設計の下書き

### 判断

| 判断 | 理由と採らなかった案 |
|---|---|
| 指しているものは背景で集める | ゴーストとシェルの数だけ `descript.txt` と `install.txt` を読む。UI で読むと止まる |
| 確かめ直しから移し終わりまで、入口を断る。断れない戻しでは候補から外す | 消えかけのフォルダを次のバルーンに選ばせない。フォルダの名前を先に変える案は、ごみ箱から元の場所へ戻せなくなる |
| ごみ箱は `IFileOperation` | 項目ごとに、消える前に止められる。`SHFileOperationW` には止める口が無い。ファイルを自分で消す案は戻せない |

### 型

```rust
/// 消せない理由。
pub(crate) enum KeepReason { InUse, Alias, DefaultBalloon, TemporaryRoot, BesideExe, OutsideStore, Linked, Unresolved }
/// 消してよいと確かめた場所（実体のパス）。`judge` だけが作る。
pub(crate) struct Deletable { real: PathBuf, expected: PathBuf }
pub(crate) fn judge(
    roots: &BasewareRoots, exe_dir: Option<&Path>, ghost_dir: &Path,
    balloon: &BalloonEntry, in_use: &[PathBuf],
) -> Result<Deletable, KeepReason>;
impl Deletable {
    /// ごみ箱へ渡す直前の確かめ直し（背景のスレッド）。実体が変わっていれば断る。
    pub(crate) fn still_same(&self, in_use: &[PathBuf]) -> Result<(), KeepReason>;
}

/// 指しているゴーストかシェル。
pub(crate) struct Designator { pub ghost: String, pub shell: Option<String>, pub how: DesignatedAs }
pub(crate) enum DesignatedAs { Recommended, Standard, Companion }
pub(crate) fn designators_of(roots: &BasewareRoots, balloon_dir: &Path) -> Vec<Designator>;

pub(crate) enum RecycleError { ComInit(String), NotRecyclable, Refused(String), Left(PathBuf), Permanent }
/// 前提: 呼ぶスレッドで COM（STA）を初期化済み。`Ok` ならフォルダはもう無い。
pub(crate) fn move_to_recycle_bin(target: &Deletable) -> Result<(), RecycleError>;
```

`areka-interface` の `marks.rs` に、印 `BarredBalloon(Option<RealPath>)` と、読む関数 `barred_balloon` を足す。値が在る間が「削除の間」である。印は、削除の窓口が段から計算して書く。

起動の鎖の引数（`shell-companion-balloon` が足す、引き継ぐシェル `running`）を、次の型にまとめる。

```rust
#[derive(Clone, Copy, Default)]
pub struct ChainContext<'a> {
    /// 引き継ぐシェル（読み直し）。
    pub running: Option<&'a str>,
    /// 候補の一覧から外すフォルダ（消している途中のバルーン）。
    pub exclude: Option<&'a Path>,
}
```

`exclude` は `balloons_for` の直後に一覧から外すので、どの段も選ばない。2 つの根が同じ場所を指すことがあるので、比べるのは実体のパスにする。動いている間の `boot_into`・`boot_extra_seat_with` が `barred_balloon` の値を渡し、最初の起動は無しを渡す。最後の手段で既定のゴーストを解くときも同じ値を使う。外した結果が空なら、今の `NoBalloon` と同じに最後の手段へ進む。

### 消してよい場所の判定（`judge`）

順は次のとおりで、確かめられなければ断る。

1. **置き場**: 一時でない根の `balloon\` の直下か、今のゴーストの `balloon\` の直下であること。後者は、ゴーストのフォルダ自身が、一時でない根の `ghost\` の直下にあるときだけ認める。エイリアスのゴーストと、起動の引数で渡した根の外のゴーストは `OutsideStore`。バルーンのエイリアスは `Alias`、一時の置き場は `TemporaryRoot`。
2. **実体のパス**: `canonicalize(根)` に `balloon\<名>` か `ghost\<名>\balloon\<名>` をつないだものが、`canonicalize(消すフォルダ)` と同じ（綴りは `same_root` の決まり）であること。違えば `Linked`、引けなければ `Unresolved`。`real_dir` を crate の外から呼べるようにして使う。
3. **使用中**: 全部の席の `current.balloon.dir` の実体のパスと比べる。引けない席があれば、使用中と同じに断る。
4. **`areka.exe` の隣**: 根のバルーンは `plan_copy(StoreKind::Balloon, バルーン)`、ゴーストの中のものは `plan_copy(StoreKind::Ghost, ゴースト)` が `Copy` を返せば `BesideExe`。zip の形（利用者ごとの置き場を使っていない）では消せる。
5. **既定のバルーン**: フォルダ名が `DEFAULT_BALLOON_FOLDER` なら `DefaultBalloon`。

同じ判定を、メニューを開くとき・`claim`・ごみ箱へ渡す直前（`still_same`）の 3 回行う。最後の 1 回は、`claim` が渡した使用中の一覧を使う。そこから OS が動くまでの一瞬に、ほかのプロセスがフォルダを接続点へ替えることまでは防げない。

### 指しているものの集め方（`designators_of`・背景のスレッド）

`list_ghosts` のゴーストごとに `balloons_for` を引き、次の指定をそれぞれ `find_balloon`・`find_balloon_by_name` で引いて、消すフォルダと同じ場所ならその名前を載せる。

- ゴーストの推奨の 2 つ・標準の 2 つ・同梱の最初の 1 個。
- `shells_for`（隠しを含む）の各シェルの標準の 2 つと同梱の最初の 1 個。

段の先後は見ない。上の段に別の指定が在っても、書かれていれば「指している」と数える。フリーシェルは全部のゴーストで見えるので、シェルのフォルダで重なりを除き、1 回だけ載せる（ゴーストの名前は付けない）。

### 窓口の段（`BalloonDeleteDesk`・同時に 1 つ）

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Surveying: menu
    Surveying --> Asking: designators
    Asking --> Idle: no or not shown
    Asking --> Deleting: yes and claimed
    Asking --> Idle: claim refused and told
    Deleting --> Idle: done or failed and told
```

- **確かめ直し（`claim`）**: UI のスレッドで `judge` をもう一度通し、どの席にも切り替え・読み直し・リセット・呼び出しが無く、更新とインストールが忙しくないことを見る。通れば段を `Deleting` にする。同じ関数の中で行うので、間に別の操作は入らない。
- **断る入口**（6 つ）:
  - `request_skin_switch_with`・`accept_switch`・`start_call` は `warn!(balloon_deleting)` を残して今の `Busy` を返す。
  - `request_reload` は、判定 `overlap_or_context` で断る（断りの理由 `RefusedReason::BalloonDeleting`・台本と MCP のどちらの要求でも）。`start_shiori` が `OnDestroy` を送るより前である。シェル・バルーン・descript の読み直しは `accept_skin` を直に呼ぶが、同じ判定を先に通る。`claim` は読み直しの印が在れば断るので、`OnDestroy` の後に削除が始まることも無い。
  - インストールの机は、次の書庫を渡さずに待つ。更新の受け付けは断る。
- **設定のリセット**: `shell-companion-balloon` の `request_ghost_reset` の「忙しくないか」の判定に、`barred_balloon` を足す。足すのはこの spec である。
- **断れない道**: SHIORI が落ちた席の戻し（`fall_back_seat` → `switch_to_default` → `boot_into`）は止めず、`ChainContext::exclude` で候補から外す。`LastResort::Kept` のバルーンは使用中なので、消す対象にならない。
- **知らせ**: 失敗したときと `claim` で断ったときは、`tell_not_done` で題と理由を出す。成功は知らせない。次にメニューを開くと一覧から消えている。
- **途中の終了**: `Deleting` は終了の待ち（`WorkGate`）に登記し、移し終わるまで今の上限の時間だけ待つ。

### ごみ箱（`recycle.rs`・`unsafe` はここだけ）

- 専用のスレッドを STA で初期化し、`still_same` を通してから、`IFileOperation` に 1 つのフォルダを渡す。旗は `FOF_NOCONFIRMATION`・`FOF_SILENT`・`FOF_NOERRORUI`・`FOF_WANTNUKEWARNING`・`FOFX_RECYCLEONDELETE`・`FOFX_EARLYFAILURE`。
- **移せないときは必ずやめる**: 自前の `IFileOperationProgressSink` を `Advise` で付ける。
  - `PreDeleteItem` に届いた旗に `TSF_DELETE_RECYCLE_IF_POSSIBLE` が無ければ `E_ABORT` を返す。項目が消える前に止まり、`NotRecyclable` になる見込みである。`FOF_WANTNUKEWARNING` は二重の守りとして残す。
  - `PostDeleteItem` に、ごみ箱の中の新しい項目が届かなければ `Permanent` とし、`error!` と知らせを残す。守りが破れたことに気付くためのもので、ここからは戻せない。
  - 終わりの値と `GetAnyOperationsAborted` を見た後、フォルダが残っていないことを自分でも確かめる。
- **この OS の働きは知識で書いたもので、このリポジトリでは確かめていない**。下の測定で確かめる。**測定が済むまで、メニューの枠を登記しない。**
- 測定で `PreDeleteItem` が頼れないと分かったら、移せると事前に確かめられたドライブのバルーンだけを `judge` で通し、確かめられないドライブでは断る。どのドライブでも確かめられないなら、メニューを出さずに開発者へ報告する。
- 束縛: `areka.txt` に `FileOperation`・`IFileOperation`・`IFileOperationProgressSink`・`SHCreateItemFromParsingName` と旗を足す。受け手を自前で実装するので `--implement` を足す（前例は `areka-emo-text.txt`）。外部クレートの追加は 0。
- 同じ置き場を使う別の areka の使用中は見えない。使っているファイルがあれば OS が断り、`Left` になる見込みである。

### 記録と失敗

| 出来事 | 扱い | 記録 |
|---|---|---|
| 選べない | メニューで灰色 | `debug!(balloon_delete_kept, reason)` |
| 済んだ | — | `info!(balloon_deleted, dir, designators)` |
| 失敗（移せない・使用中のファイル・COM の失敗・一部が残った） | フォルダは残る。知らせを出す | `error!(balloon_delete_failed, dir, reason, left)` |
| 完全に消えた（`Permanent`） | 知らせを出す | `error!(balloon_delete_failed, reason=permanent)` |
| 確かめ直しで断った | 知らせを出す | `warn!(balloon_delete_refused, reason)` |
| 削除の間に入口が断った | 今の `Busy` など | `warn!(balloon_deleting)` |

### 画面の文

| 場面 | 題 | 本文に載せること |
|---|---|---|
| 指定なし | バルーンを削除します | 名前・フォルダ・「ごみ箱へ移します。よろしいですか？」 |
| 指定あり | 使われる予定のバルーンです | 上に加えて、指しているゴーストとシェル（5 つまで・残りは数）と、どの指定か |
| 行えなかった | 削除できませんでした | 理由 |

### ファイル

| ファイル | 役目 |
|---|---|
| `crates/areka/src/balloon_delete/mod.rs` | 窓口（調べる → 尋ねる → 確かめ直す → 移す） |
| `crates/areka/src/balloon_delete/judge.rs`・`survey.rs`・`recycle.rs` | 場所の判定・指しているもの・ごみ箱 |
| `crates/areka/src/balloon_delete/{balloon_delete,judge,survey,recycle}_tests.rs` | 上の 4 つのテスト |
| `crates/areka/src/menu/delete_balloon_frame.rs`・`delete_balloon_frame_tests.rs` | 「バルーンを削除」の枠 |
| 変える: `areka/src/menu/{mod,captions,icons,layout}.rs` | 枠 `DeleteBalloon`（「更新・インストール・置き場」のまとまり）と、`mod.rs` での登記 |
| 変える: `areka-interface/src/marks.rs`・`areka/src/body_register.rs`・`areka/src/main.rs` | 印・窓口の登録・`balloon_delete` の宣言 |
| 変える: `areka-session/src/{shell_balloon_switch,ghost_switch_entry,ghost_call,reload,ghost_reset}.rs` | 削除の間の断り |
| 変える: `areka-session/src/{boot_config,ghost_switch_boot,ghost_seat_extra}.rs` | `ChainContext` と候補から外すこと |
| 変える: `areka/src/install/desk.rs`（795 行）・`areka/src/update/desk.rs`（839 行） | 待つ・断る |
| 変える: `areka-ghost/src/catalog_roots.rs` | `real_dir` を開く |
| 変える: `crates/tool-bindings/src/areka.txt`・`areka/src/bindings.rs` | 束縛 |
| 文書: `doc/compat-architecture.md` §8・`dist/README.txt`（かマニュアルの章）・`doc/freeshell.md`・`.kiro/steering/tech.md` | 受け入れ基準 14〜16 と、`IFileOperation` を `areka` の束縛で呼ぶことの 1 行 |

### テスト（Windows・`recycle_tests` のほかは偽のごみ箱）

| ファイル | 確かめること |
|---|---|
| `judge_tests` | 消せない理由の全部。**エイリアスのゴーストの中・引数で渡した根の外のゴーストの中・途中（`balloon\` かゴーストのフォルダ）がジャンクションのもの**を断る。接続点の先を別の綴りで使っている席が在れば断る。隣のゴーストの中のもの。ゴーストの中・根・zip の形の `areka.exe` の隣は消せる。判定の後に末尾が接続点へ替わると `still_same` が断る |
| `survey_tests` | 推奨・標準・同梱、シェル（隠し・フリーシェル）。ゴーストの中の同じ名前が先に当たるゴーストでは、根のものを指していないと数える |
| `balloon_delete_tests` | 段の進み方。「いいえ」・抑止・確かめ直しの断り・失敗・一部が残る。間は 6 つの入口とリセットが断るか待つ。**削除の間の `\![reload,shiori]` で `OnDestroy` が 0 件。削除の間に落ちたゴーストの戻しが、消している途中のバルーンを選ばない。** 記憶が変わらない。戻したフォルダを履歴がまた使う |
| `recycle_tests` | 受け手の判定を OS なしで確かめる。一時フォルダの本物のフォルダを 1 つ移し、元の場所から消えること。無いフォルダは `Err`。本物のごみ箱に小さいフォルダが 1 つ残る（画面を出さず、名前は毎回替える） |
| `delete_balloon_frame_tests` | 並び・選べる条件・読み取りだけで灰色 |

## 測ること（実装の最初のほうのタスク）

下の答えは仮のもので、確かめていない。違えば、要件・設計・コードを直す。

| # | 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| 1 | Windows: ごみ箱の無いドライブ（ネットワーク・取り外しのできる媒体）・「ごみ箱に入れずに削除する」設定のドライブ・容量を超えるフォルダ | どれも `PreDeleteItem` で止まり、何も消えない | `recycle.rs` の受け手と旗。頼れなければ「ごみ箱」の節の代わりの形（確かめられないドライブでは断る） |
| 2 | Windows: 使用中のファイルのあるフォルダ | 1 つも移さずに失敗する | `recycle.rs` の旗と、失敗の知らせの文 |
| 3 | Windows: 中に接続点の在るフォルダ | 先を消さずに一緒に移る | 先まで消えるなら、中に接続点の在るフォルダを `judge` で断る |
| 4 | SSP: 指定の無いバルーンの削除で確認が出るか・シェルの標準と同梱も警告の対象か | areka はどちらでも尋ね、シェルと同梱も挙げる | `survey.rs` の指定の一覧。必ず尋ねることは、SSP と違っても変えない（A6） |

## Scope

- **In**: メニューからのバルーン 1 つの削除、指定されたバルーンの警告、消してよい場所の判定、ごみ箱、削除の間の守り、対応表と説明、決定論のテスト。
- **Out**: ゴーストとシェルの削除、まとめて削除、バルーンの一覧の窓、削除の取り消し（ごみ箱が持つ）、台本と MCP からの削除、別のプロセスの使用中の調べ。

## Out of Boundary

- 尋ねる机 `AskDesk` と `Dialog::Caution`・`tell_not_done`、推奨の警告、設定のリセットの中身（`shell-companion-balloon`）。
- 台本の同意の窓（`script-consent-window`）。

## Upstream / Downstream

- **Upstream**: `shell-companion-balloon`（**着地の後に始める**）。使う物は次のとおり。
  - `AskDesk`（`areka-session/src/ask_desk.rs`）と、`alert.rs` の `ask_caution`・`tell_not_done`。
  - 読み手 `recommended_balloon_keys`・`shell_standard_balloon_keys`（と、今ある `standard_balloon_keys`・`companion_balloon`）。
  - `find_balloon`・`find_balloon_by_name`、起動の鎖の引数 `running`、`request_ghost_reset`。
- **Downstream**: なし。

## 重なる spec

| spec | 重なる所 | 約束 |
|---|---|---|
| `network-update-canon-order` | 更新の受け付け・`reload.rs` | 断りは更新の判定と別の印 `BarredBalloon` で行う。手で頼んだ更新も自動の更新も、始める条件に「削除の間でない」を足す |
| `audit-app-leftovers`・`timer-raise-directives` | `ghost_switch_boot.rs` の `take_down` | この spec が触るのは `boot_into` のバルーンを決める所だけ |
| `double-boot-guard` | 別の areka が使うバルーン・`alert.rs` | この spec は別のプロセスの使用中を調べない。あちらは場面 `AlertScene` を足す |
| `master-folder-resolve`・`ghost-uuid` | 読み手・`find_balloon_by_name` | 今ある関数を通すので、あちらの置き換えがそのまま効く |
| `script-consent-window` | 尋ねる画面 | 台本からは削除できないので、重ならない |

## Constraints

- 規模の見立て: **9〜10 タスク**（束縛と受け手とごみ箱・測定・場所の判定・調べ・窓口・入口の断りと戻し・メニュー・文書）。
- 順: `shell-companion-balloon` の後。`areka-session` の切り替えの道と `menu/` を触るので、同じ所を変える spec と実装の時期を重ねない。
- 記憶の書き換えはしない。読み取りだけの起動では何も消さない。
- 見つからないことと確かめられないことは、どちらも「消さない」に倒す。

## 申し送り（`double-boot-guard` より・2027-01-02・着地）

- **変わった事実**: `crates/areka/src/install/desk.rs` は 907 行になった（設計の見積もりは 857 行）。`hand_next_order` は、ほかの areka から届いた依頼（`InstallOrigin::Handoff`）も同じ列から出し、結果を札で返す。
- **見直しが要る論点**: 消している最中のバルーンへ入れる依頼を待たせるとき、引き渡しの依頼も待たせる。2 つ目の areka はもう終わっているので、断ったことは記録にだけ残る。
- **参照先**: `completed/double-boot-guard/design.md` の `HandoffDesk`。
