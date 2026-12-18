# 設計の検証: scope-currentmonitor-property

> 2026-12-18・本ブランチ（`c47a32f4b` の時点）。`kiro-validate-design` の手順（分析 → 重大な問題 → 良い点 → GO/NO-GO）で、対話なしで検証した。
> 読んだもの: `spec.json`・`requirements.md`・`design.md`・`research.md`・steering（`tech.md`・`structure.md`・`logging.md`・`roadmap.md` の C43 の行）・C43 のほかの spec の `brief.md`。

## 1. 要約

設計は、隣の `currentghost.scope(ID).rect` の読み手（表・窓の矩形の読み・差し替え口・数の形・選択子）をそのまま使い、新しいファイル 1 つに 4 つの名前の読み手を置く。既存のファイルへの変更は `ghost_session_scope_rect.rs` の 2 か所だけで、毎フレームの仕事は増えない。実装へ進める状態だが、要件 8.1 の書き方と設計のテストの方針が食い違う点、C43 のほかの spec と重なるファイル、失敗が続くときの記録の段の 3 点を、設計ディスカッションで決める必要がある。

## 2. 実物と突き合わせた点

| 設計の記述 | 確かめた結果 |
|---|---|
| `wire_reader` が表を作り、`ScopeRectReadSeam` が無ければ `os_window_rect` を使い、最後に `put_seat_state` を呼ぶ | 一致（`crates/areka-session/src/ghost_session_scope_rect.rs` の `wire_reader`）。`put_seat_state` の手前なら `table` を借りて渡せる |
| `ScopeWindowTable` の中身は兄弟のモジュールから見えない | 一致（`pub(crate) struct ScopeWindowTable(BTreeMap<…>)`・中身の欄は非公開）。`ScopeWindowKeys` の欄は既に `pub` |
| `ghost_session_scope_rect` は `ghost_session.rs` で `#[path]` つきの `pub mod` | 一致。新しいモジュールを同じ並びに足せば `crates/areka` のテストから引ける |
| 4 つの名前は鍵の表に行が無く、根の行（`NotSettable`）に当たる。読みは番人の後に読み手へ落ちる | 一致（`crates/areka-sylphya/src/keytable.rs` の `KEY_TABLE`・`reader.rs` の `lookup`）。`currentmonitor.dpi` だけが `fast` の行を持つ |
| `currentmonitor.dpi` の行の書き込みの記述が `FixedWriterOnly` の文と食い違う | 一致（台帳は `NotSettable` の文・`actor.rs` の `warn_refused` は `FixedWriterOnly` の文を出す）。台帳の行番号 `actor.rs:435-440` も今の位置（441〜445）とずれている |
| `MONITORINFOEXW` は `base: MONITORINFO` を持ち、`GetMonitorInfoW` へ `&mut info.base` を渡す | 一致（wintf の `display_config.rs` の `gdi_device_name`・`crates/wintf/src/bindings.rs`） |
| 束縛は `crates/tool-bindings/src/areka-session.txt` の `--filter` に足して作り直す | 一致。`MONITOR_DEFAULTTONEAREST`・`MonitorFromWindow`・`RECT`・`SetThreadDpiAwarenessContext` は既に在り、実機テストの `MonitorFromWindow` も足さずに使える |
| `get_property_tests.rs` に MCP とゴーストの道を比べる前例がある | 一致（`mod scope_rect` の `boot_with_windows`・`mcp_and_ghost_paths_answer_the_same_window_rects`） |
| 台帳の 4 行は `vocabulary-only`・持ち主は本 spec | 一致（`doc/ukadoc-coverage/ledger/property.toml`） |
| C43 の約束（`areka-session` の `lib.rs` に触らない・色の深さを wintf の `ecs/window/` に足さない） | 守っている。設計は 2 つとも「触らないファイル」に挙げている |

## 3. 重大な問題（3 件）

### 問題 1: 要件 8.1 の「またがる窓・画面の外の窓」を決定論のテストで確かめる約束を、設計は果たしていない

**中身**: 要件 8.1 は「またがる窓・画面の外の窓」を、偽のモニターの構成を差し込んだ決定論のテストで確かめると書く。設計はモニターの選び方を OS（`MonitorFromRect`＋`MONITOR_DEFAULTTONEAREST`）に任せ、本番のコードに選び方を置かない（`research.md` 決め 3）。そのため決定論のテストで確かめられるのは「窓の今の矩形がモニターの読みへ渡り、返った値をそのまま答える」配線だけになる。さらに設計は、テストの側に「重なりが最も大きい・重ならなければ最も近い」を選ぶ偽の関数を書くとしている。この関数はテストの中で自分の計算を確かめるだけで、本番の選び方は何も確かめない。

**影響**: 要件の文面のままでは、実装の検証（`/kiro-validate-impl`）で 8.1 の 2 つの場面が「確かめた」と言えない。テストの側の選び方の関数は、本番と関係の無いコードを増やす。

**推奨**: OS に任せる設計を保つ。そのうえで次の 3 つを直す。
1. 要件 8.1 の「またがる窓・画面の外の窓」を「窓の今の矩形がモニターの読みへ渡り、返ったモニターの値をそのまま答えること」と書き直し、設計の Requirements Traceability の 5.1・5.2 の行に「選び方は OS が持ち、実機テストと `research.md` 9.2 の測りで確かめる」と書く。
2. 偽の「矩形 → モニター」は、重なりや距離を計算せず、渡された矩形を記録して決めておいた値を返す関数にする。
3. 実機の `#[ignore]` テストに、モニターが 2 枚以上あるときだけ、2 枚にまたがる矩形を `EnumDisplayMonitors` の値から組んで、重なりの大きいほうが返ることを足す（1 枚の机では飛ばす）。今の設計の「遠く離れた矩形でも値を返す」（5.2）はそのまま残す。

### 問題 2: C43 のほかの spec と重なるファイルと、C43 の行に無いファイル

**中身**: 設計が触るファイルのうち、次のものが roadmap の C43 の行の ⑤ に無いか、ほかの C43 の spec と重なる。

| ファイル | C43 の行 ⑤ に在るか | ほかの C43 の spec |
|---|---|---|
| `crates/areka-session/src/ghost_session_scope_rect.rs`（`wire_reader` の 1 行・表の中身の `pub(crate)`） | 無い | どの spec も挙げていない（重なりは無い） |
| `crates/areka-session/src/ghost_session_scope_monitor_tests.rs`（新しいファイル） | 無い | 重なりは無い |
| `doc/COMPAT_ARCHITECTURE.md` 8 節の表の末尾 | 別の行として在る | `other-ghost-talk` の `brief.md` も 8 節に行を足す。2 つとも表の末尾に足すので、後から着地するほうで git の競合が必ず起きる |
| `doc/ukadoc-coverage/report/summary.md`（機械で作り直す） | 無い | `other-ghost-talk` は台帳 `sakura-script.toml`・`shiori.toml` を変えるので、同じ報告が作り直される |
| `crates/areka/src/mcp/get_property_tests.rs` | 在る | 挙げている spec は無い。ただし `window-snap` が `ScopePlacement` に欄を足すと、この試験の `placement()` を含む約 32 か所の書き方が変わる（`window-snap` の範囲が決まっていないので可能性だけ） |

**影響**: どれも振る舞いの衝突ではなく、着地の順で起きる文書と試験のファイルの競合になる。放っておくと、後から着地する spec の `/kiro-complete` で競合を解く手間が増える。

**推奨**: 設計の「Modified Files」に次の 3 つを足す。
1. 8 節の行と `summary.md` は、着地の直前に main を取り込み、8 節は両方の行を残し、`summary.md` は `cargo run -p ukadoc-survey -- report-summary` で作り直して解く（手で直さない）。
2. `get_property_tests.rs` の新しい `mod scope_monitor` は `scope_rect` の `boot_with_windows`・`placement` を使い回し、`ScopePlacement` の書き方を増やさない。
3. C43 の行に無い 2 ファイル（`ghost_session_scope_rect.rs`・兄弟のテスト）は、ほかの C43 の spec と重ならないことを設計に書く（今は Open Question 3 に一部だけ在る）。

### 問題 3: 読めない状態が続く環境で、読むたびに `warn!` が出る

**中身**: 設計は、モニターを読めないときと色の深さを読めないときに、読まれるたびに `warn!` を 1 件出す（Error Categories の表・Open Question 2）。要件 7.7 は「通常の読み取りのたびに警告以上を残さない」と書き、4.2 は「読めなかったことを記録に残す」と書く。`EnumDisplaySettingsW` がその装置名で失敗し続ける環境（間接表示のドライバーや遠隔の画面など）では、その利用者にとって失敗が通常の状態になり、台本が `bpp` を読むたびに `warn!` が増え、`get_log` の履歴も埋まる。

**影響**: 要件 7.7 の「通常の読み取り」をどう読むかで、設計が要件を満たすかが変わる。

**推奨**: 読み手（`ScopeMonitorSource`）1 つにつき最初の 1 回だけ `warn!`、以後は `debug!` にする（`AtomicBool` 1 つ・実行系を作り直せば最初に戻る）。4.2 の「記録に残す」は `debug!` でも満たし、7.7 も満たす。毎回 `warn!` のままにするなら、要件 7.7 の「通常」に読めない環境を含めないと要件へ書き足す。

## 4. 良い点

1. **既存の道をそのまま使い、変更が小さい。** 表・窓の矩形の読み・差し替え口・数の形・選択子を `scope.rect` と分け合い、新しい差し替え口は「矩形 → モニター」の 1 つだけにした。既存のファイルへの変更は `wire_reader` の 1 行と表の中身の可視性だけで、系・控え・資源を足さない（プル・毎フレームの仕事は 0）。2 つの名前が同じ窓の矩形から答えるので、要件 1.2・8.3 の「比べられる」が作りの上で保たれる。
2. **判断の根拠を実物と測りで確かめてある。** 2 枚のモニター（片方は HDR）の机で、PMv2 の下の `GetMonitorInfoW` が SSP 2.9.34 と同じ `-2560,195,0,1795` を返すこと、HDR でも `dmBitsPerPel` が `32` であること、`MonitorFromRect` がまたがる矩形と離れた矩形に何を返すか、1 回の費用（約 2 µs）を測った。束縛の名前がメタデータに在ること、台帳の検査（`ImplementedWithoutEvidence`・`DomainReportStale`）で要る作業も事前に押さえてある。

## 5. 判定

**GO**

**理由**: 3 件の問題はどれも作りの方針を変えず、要件の文面・試験の偽の関数・記録の段・着地の手順を直せば解ける。C43 の約束（`lib.rs` に触らない・wintf の `ecs/window/` に色の深さを足さない）は守っており、ほかの C43 の spec とコードのファイルは重ならない。

**次の手順**:
1. 設計ディスカッション（`/kiro-design-discussion scope-currentmonitor-property`）で問題 1〜3 を決め、要件 8.1（問題 1）と、必要なら 7.7（問題 3）、設計を直す。
2. その後 `/kiro-spec-tasks scope-currentmonitor-property` でタスクを作る。
