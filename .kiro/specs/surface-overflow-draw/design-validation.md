# 設計の検証: surface-overflow-draw

- 日付: 2026-12-23
- 対象: `design.md`（`d55ca96`）。`requirements.md`・`research.md`・`spec.json`・steering と、実コードに照らした。
- やり方: 設計が名指しした行と、窓の矩形・座標・DPI を扱う Win32 の呼び出しを `crates/` 全体で探して読んだ。Windows での組み立てと実測はしていない。
- パスは `crates/` からの相対で書く。

## まとめ

**判定: GO（下の重大な指摘 2 件を `design.md` に反映してからタスクを作る）。**

`WindowPos` を立つ矩形のまま持ち、OS との境目だけで余白を足し引きする骨組みは、今のコードに合っている。指摘 2 件は、どちらも骨組みを変えずに、該当する節へ数行足せば直る。M9（OS が窓を引き伸ばさないか）は骨組みを変えうるが、設計が最初のタスクで測り、開発者の判断を待つと決めているので、NO-GO の理由にはしない。

## 重大な指摘

### 🔴 1. 余白だけが変わったとき、Visual の位置を書く係が動かない

**問題**: 設計は `visual_property_sync_system` に、描画面の持ち主の位置 `−(左, 上)` と窓の根の位置 `+(左, 上)` を書かせる。しかし、この係は `PropertySyncFilter` に並ぶ部品が変わったときだけ回る。余白だけが変わる回は、持ち主の `Arrangement` も `GlobalArrangement` も変わらない（設計がそう保証している）。`VisualGraphics` も、描画面を作り直す係は読むだけで変化の印を立てない。設計は `deferred_surface_creation_system` と `update_draw_trees` には見る変化を足すと書いているが、この係については値しか書いていない。

**影響**: 初めの表示は `VisualGraphics` が新しいので正しく出る。見えている間に余白を変えると、窓と描画面は広がるのに Visual の位置は古いまま残り、絵が余白の分ずれ続ける。1 フレームのずれ（3.6）ではなく、次に別の変化が来るまで直らない。

**直し方**: 「SurfaceInsets」の表の `visual_property_sync_system` の行に、`PropertySyncFilter` へ `Changed<SurfaceInsets>` と `Changed<WindowInsets>` を足すと書く。T10 には、見えている間に余白だけを変え、窓の根と持ち主の `Visual.Offset` を読んで、和が 0 になることを確かめる項を足す。

**要件**: 3.2・3.3・1.1

**根拠**: `design.md`「SurfaceInsets」の表と「余白が変わるフレーム」。`wintf/src/ecs/graphics/systems/visual_sync.rs:49`（見る変化）・`:384`（窓を飛ばす所）、`wintf/src/ecs/graphics/systems/surface.rs` の `SurfaceCreationData`（`&VisualGraphics` を読むだけ）。

### 🔴 2. DPI を引き直す手順が、同じ値の書き込みと、設定での拡大率の変更を扱っていない

**問題**: 設計の `WM_DPICHANGED` は「`standing_dpi` が答えれば、OS の値の代わりにその値を書く」とだけ決めている。2 つの場合が抜けている。

- **同じ値を書く**: 余白だけが隣のモニタに載って OS が 144 を知らせると、立つ矩形の 96 を 96 の上に書く。今の書き方は値を比べずに代入するので `Changed<DPI>` が立つ。DPI の相はこれを受けて、寸が同じでも位置を射影し直す。`kind=windpi` の行も 1 行出て、遷移の判定器の本数が増える。
- **知らせの値を捨てる**: 利用者が Windows の設定で拡大率を変えると、立つ矩形のモニタは変わらず DPI だけが変わる。`WM_DPICHANGED` を受けた時点で `GetDpiForMonitor` が新しい値を返すかは、設計にも測る値の表にも無い。古い値が返ると、OS の正しい値を捨てる。後で `redrive_window_dpi_for_updated_monitors` が直す見込みだが、余白のある窓だけ遅れる。

**影響**: 7.1（余白だけがかかっても表示の倍率・作業領域を変えない）と R4 の合格の条件（記録が 1 度も行き来しない）を、余計な変化の印と行が崩す。後の場合は 7.5 が守られない。

**直し方**: 「StandingMonitor」の決めを次の 3 つに書き替える。

1. 立つ矩形のモニタと `MonitorFromWindow` の答えが同じなら OS の値を使う（`WM_DPICHANGED` では知らせの値、`WM_WINDOWPOSCHANGED` では `GetDpiForWindow`）。違うときだけ `GetDpiForMonitor` の値を使う。
2. 余白のある窓では、どちらの知らせでも、今の `DPI` と違うときだけ書き、`windpi` の行も書いたときだけ出す。余白の無い窓の道は変えない（9.1）。
3. M3 に「余白のある窓で、設定から拡大率を変える」を足す。T7 に、同じ値なら `Changed<DPI>` も `windpi` の行も出ないことと、同じモニタの中の拡大率の変更で知らせの値を採ることを足す。

**要件**: 7.1・7.5・10.8 ⑷

**根拠**: `design.md`「StandingMonitor」・M3・T7・R4。`wintf/src/ecs/window_proc/window_pos.rs:394`（比べずに代入）、`areka-runtime/src/frame/dpi.rs:310`（`Changed<DPI>` で拾う）と `dpi_phase_handled` の doc（報告が `None` でも位置を射影する）、`wintf/src/ecs/layout/systems/monitor_systems.rs:489-493`（同じ値の行は判定器の本数を水増しするので出さない決まり）。

## 軽い指摘

| # | 指摘 | 根拠 | 直し方 |
|---|---|---|---|
| 1 | `rect` の読み手が、余白込みの矩形を答える隙間がある。`standing_rect` が `None` を返した直後に UI スレッドが初めて余白を書くと、続く `GetWindowRect` は広がった窓を読む（4.3・4.4） | `areka-session/src/ghost_session_scope_rect.rs:322`。読み手は窓のスレッドを待たない | `GetWindowRect` の後でもう 1 度 `standing_rect` を読み、答えればそちらを使う |
| 2 | 失敗の後に絵と窓が食い違ったまま残る。窓の書き込みに失敗すると「次に両方を書く指令」を待つが、それを積む者が決まっていない。描画面を作れないときも、Visual と窓は新しい余白で動くので、「前の絵を保つ」とは書けない | `design.md`「流しの手順」3 と「Error Handling」、`wintf/src/ecs/graphics/systems/surface.rs:288`（失敗しても次の回に試し直さない） | `target ≠ applied` の窓には、次のフレームで指令を 1 回だけ積み直す。描画面を作れないときに絵がずれることは「Error Handling」に書く |
| 3 | T2 の「外形の内側は余白 0 の絵とバイトで一致する」は、125%・150% で絵が外形をまたぐと成り立たない。原寸のまとめを `LINEAR` で拡大するので、外形の縁の画素が、余白 0 では透明と、余白ありでは隣の絵と混ざる。決め 3 の「画素が変わらない」も縁では言えない | `wintf/src/ecs/graphics/visual/draw/command.rs:119`（既定は `LINEAR`）、`builder.rs` の `sheet_aabb` | バイトの一致は、縁の 1 画素を除くか、絵が外形の内側に収まる場合に限る。縁は 1.1（続いた 1 つの絵）の側で確かめる |
| 4 | `read_facts` で枠を無条件に差し替えると、隠れた窓・最小化した窓でも枠が答えられ、座れる窓に見える | `wintf/src/ecs/window/other_window.rs:200-205`（見える窓だけ枠を読む） | 枠が読めたときだけ、立つ矩形へ置き換える |
| 5 | 箱のはみ出しの `warn!` が「はみ出した部分は窓の端で切れる」と書いたまま残り、余白がある間は事実と違う（6.5） | `areka-emo-text/src/actor_box.rs:512` | 「見せる範囲の端で切れる」に直し、「変えるファイル」に足す |
| 6 | `noted` に上限が無い。上限を越える値を毎フレーム変えて渡されると、覚えと `warn!` が増え続ける | `design.md`「TargetOverflow」 | 覚える数に上限を置き、越えたら 1 度だけ「以後は記録しない」と残す。2.7 の「値ごとに 1 度」から外れるので、設計の討議で決める |
| 7 | 取っ手が外れた後も、窓が消えるまで `WM_WINDOWPOSCHANGED` は届きうる。`note_standing` が新しい行を作ると、使い回された取っ手に古い矩形が残る | `wintf/src/ecs/window/window_handle.rs` の `on_window_handle_remove`（OS の窓の破棄は後） | `note_standing` は、足し引きの表に在る窓だけを更新すると書く |

## 境目ごとの確かめ

| 境目 | 結果 |
|---|---|
| 指令の束・1 本ずつの書き込み | `window_pos_args` の 1 か所を通る。重なりだけを直に書く `window_band.rs`・`zorder_chain_apply_os.rs` は位置と大きさを変えない |
| 配置の指令との順 | `enqueue_window_set_pos` は積むのと同時に `WindowPos` も書き替える。`UISetup` で `WindowPos` を読む `apply_window_insets` は、同じフレームの移動を古い位置で上書きしない |
| `WM_WINDOWPOSCHANGED` | 入口で `contract` を掛ければ、`WindowPos` と `BoxStyle` の両方が立つ矩形になる。`WM_MOVE`・`WM_SIZE` で矩形を読む所は無い |
| `WM_NCHITTEST`・マウス・ダブルクリック・ホイール | 座標を読むのは `mouse_move.rs`・`mouse_click.rs`・`nchittest_cache.rs` で、設計の一覧に在る。ダブルクリックは `mouse_click.rs` を通り、ホイールは位置を読まない |
| ドラッグの再入（`drag/reentry.rs`） | 一覧に無いが、直さなくてよい。OS のクライアント座標を OS に画面座標へ直させるので、余白が在っても正しい |
| ツールチップ・`char_watch.rs` | `WindowPos` から計算するので、そのままで正しい |
| メニュー | `client_point` を OS へ渡すのは `areka/src/menu/win32.rs` だけで、設計のとおり |
| ファイルのドロップ | `WM_DROPFILES` の受け手は位置を読まない。透過の切り替えに従う（M7 で測る） |
| 窓の生成 | 立つ矩形で作られ、`Added<WindowHandle>` で同じフレームの終わりに広がる |
| 負の座標の縮約 | `unscale_coord` は床方向に丸めるので、外形の外の点が 0 や外形の内側に丸め込まれない（5.4・5.5） |
| 余白 0 | 部品が無ければ今の問い合わせに印は立たない。0 に戻した後も `set_if_neq` で書かない（9.1・9.2） |

## 良い点

1. **直す所が少なく、後から足すコードも安全である**。`WindowPos` の意味を変えないので、配置・入力・ツールチップ・バルーンの読み手は、余白を知らずに正しい値を読む。境目を全部たどっても、座標の足し引きの漏れは見つからなかった。
2. **推し量りと確かめた事を分けている**。外れたときに直す所を M1〜M9 の 1 つずつに書き、骨組みを変えうる M9 を最初に測って開発者の判断を待つ。

## 判定と次の手順

**GO**。要件は全部、部品とテストに割り当てられている。今の層の向きと、位置を書く口を 1 つに保つ決まりにも反しない。

1. 重大な指摘 1・2 を `design.md` に反映する。
2. 軽い指摘を設計の討議で決める。6 は要件 2.7 に触れるので、開発者が決める。
3. `/kiro-spec-tasks surface-overflow-draw` でタスクを作る。最初のタスクは `pilot-window-overflow` とし、M9 の結果を開発者が見るまで残りに進まない。
