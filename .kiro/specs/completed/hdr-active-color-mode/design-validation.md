# 設計の検証: hdr-active-color-mode

- 対象: `.kiro/specs/hdr-active-color-mode/design.md`（要件 `requirements.md`・調べ `research.md` §3・§11・§12）
- 照らした実物: `crates/wintf/src/com/display_config.rs`・`display_config_tests.rs`・`crates/tool-bindings/src/wintf.display_config.txt`・`crates/wintf/src/bindings_display_config.rs`・`crates/wintf/src/com/display_info.rs`（`Once` の前例・`os_build`）・`crates/log-capture-kit/src/capture.rs`・`crates/wintf/src/ecs/graphics/systems/surface_tone.rs`・`crates/tool-bindings/src/main.rs`（`--check`）・steering（`tech.md`・`logging.md`・`product.md`）・CLAUDE.md「## Comments」
- 進め方: 対話なし（議題は設計の討議へ渡す）

## 1. 要約

設計は要件 1〜6 の全項目を `read`・`decide_hdr`・束縛の作り直し・試験・手順へ漏れなく割り当てており、今のコードの形（兄弟の試験・`header(…)`＋`..Default::default()`・`// SAFETY:`・`[display_config]` の前置き）にそのまま乗る。新しい型・ファイル・依存は無く、境界の 4 ファイル（＋research.md）に収まる。直すべき点は、実機の試験の OS の前提と、判定の `debug!` の欄の形の 2 つで、どちらも設計の討議で決められる大きさ。判定は **GO**。

## 2. 分析

### 2.1 要件との対応

- 1.1〜1.5: `decide_hdr` の `Ok(mode)` の枝で `== DISPLAYCONFIG_ADVANCED_COLOR_MODE_HDR` だけを真にし、閉包を呼ばない。1.5 は「閉包が呼ばれない」を旗つきの閉包で試験に固定できる形になっている。
- 2.1〜2.5: 成功以外の返り値すべてで倒す・build で分けない・閉包の `Err` をそのまま返す・`Once` で `info!` 1 回・ビット 1 だけ（`advanced_color_enabled` を残す）。`display_info.rs` の `static OLD_OS: Once` ＋ `info!` と同じ形。
- 3.1〜3.5: `read` の型と `MonitorOutput` は不変。SDR の白の問い・換算・`ERROR_NOT_FOUND` は今のまま。結果も「第 2 版が使えない」ことも覚えない（3.4）。
- 4.1〜4.3: 指示書に 3 つの名を辞書順で足す。今の指示書は型の番号を単独の行と `DISPLAYCONFIG_DEVICE_INFO_TYPE::{…}` の両方に書いており、設計の書き方と合う。`tool-bindings` の `--check` は実在し `no drift` を出す。生成される `DISPLAYCONFIG_ADVANCED_COLOR_MODE` は `i32` の別名（research §3.1）なので、`decide_hdr` の引数 `Result<DISPLAYCONFIG_ADVANCED_COLOR_MODE, i32>` と試験の `Ok(3)`・`Ok(-1)` は型として成り立つ。
- 5.1〜5.4: 分かれ道ごとの試験 7 本と、今の 5 本の維持。`log-capture-kit` の `capture` は「呼んだスレッドだけ」を拾う（`capture.rs` の doc）ので、`Once` を引数にして試験ごとに新しく作る判断は正しい。
- 6.1〜6.3: research.md §12 に準備・操作・見る所・期待・任意の HDR の段・結果の欄がそろっている。

### 2.2 構造と境界

- `read`（OS への問い）と `decide_hdr`（純な判定＋記録）の分け方は最小で、OS を呼ばずに全枝を試験できる。新しい公開の口は無い。
- 構造体の大きさ（第 1 版 32・第 2 版 36 バイト）と型の番号 15 は research §3.1・§3.3 で測り済み。取り違えの危うさは実機の試験で赤にする手当てがある（下の課題 1 の前提つき）。
- CLAUDE.md「## Comments」: 試験の名は振る舞いで付け、spec や要件の番号を入れないと明記している。`unsafe` には今の形の `// SAFETY:` を付けると明記している。

### 2.3 受け入れた危うさ（議題にしない）

- 24H2 より前の OS が型 15 をどう扱うかは手元で確かめていない（research §3.3）。設計は「成功以外は全部倒す」ので、87 以外が返っても今の振る舞いに戻る。古い OS が型 15 に**成功**を返し `activeColorMode` を 0 のまま残すと HDR の利用者が「HDR でない」になるが、型 15 は 24H2 で足された番号で、知らない番号には 87 を返す（§3.3 で 99 を渡して 87）見込みが高い。build で分けないことは要件 2.1 で決め済みなので、この設計では蒸し返さない。
- 24H2 より前の OS では読むたびに断られる問いが 1 回増える。読みは窓ができたときと読み直しのときだけで、毎フレームではない。

## 3. 重大な課題（最大 3）

### 課題 1: 実機の試験 `primary_monitor_answers_color_info_2` が 24H2 より前の機械で必ず赤になる

- **問題**: 設計はこの試験を「回す機械が Windows 11 24H2（26100）以降であることを前提」とするが、areka の対応 OS は Windows 10 1903 以降（`tech.md`）。24H2 より前の機械で `cargo test -p wintf` を回すと、本番の倒しの道が正しく働いていても、この試験は `color_info = v1` で必ず落ちる。要件 5.4（「全部通る」）が機械の OS に左右される形になる。research §11.4 も「設計の議論で確かめる」と未決のまま残している。
- **影響**: 古い機械で試験を回す人にとって偽の赤。逆に、無条件で前提にしたまま残すと、倒しの道の実機の配線（第 1 版の閉包が実際に問えるか）はどの機械でも確かめられない。
- **提案（推奨）**: 試験の中だけで OS の build を読み（`crate::bindings::RtlGetVersion` は既に束縛に在る。`display_info.rs` の `os_build` は非公開なので、境界の外のファイルに触らないよう試験の側で同じ数行を書く）、26100 以上なら `color_info = v2`、未満なら `color_info = v1` かつ `advanced color info 2 refused` の `info!` が出る（本番の `static` の `Once` は試験の順で既に消費されうるので、`info!` は「0 件か 1 件」で見るか、`v1` だけを見る）ことを確かめる。本番の `read` は build で分けないので要件 2.1 には触れない。
- **別案**: 前提をそのまま採り、試験の名と research §11.4 に「24H2 以降の機械を前提」と明記するだけにする（完了の全体の試験は 26300 の開発の機械で回るので実害は今は無い）。

### 課題 2: 判定の `debug!` の欄の形が tracing で 1 行に書けない形で書かれている

- **問題**: 記録の表は `debug!` を「判定のたびに 1 行」とし、欄 `active_color_mode` を「`"v2"` のときだけ」とする。tracing のマクロは呼び所ごとに欄の組が決まっているので、1 つの呼び所で欄を出したり出さなかったりはできない。`Option` を `?` で渡すと `active_color_mode=Some(0)`／`None` と出て、research §12.4 の期待（`active_color_mode=0`）と字面が合わなくなる。
- **影響**: 実装の係がどちらかを選ぶことになり、手順（§12.3・§12.4）や試験の欄の読みとずれうる。手順は「見る所」をこの欄の字面に頼っている（設計の Revalidation Triggers も記録の文言の変更を挙げている）。
- **提案（推奨）**: 呼び所を 2 つに分けると明記する — 第 2 版の枝は `debug!(color_info = "v2", active_color_mode = mode, hdr, "[display_config] hdr decided")`、倒しの枝は `debug!(color_info = "v1", hdr, "[display_config] hdr decided")`。欄の値は数のまま（§12.4 の `active_color_mode=0`・`1`・`2` と合う）。

### 課題 3: なし

（3 つ目に挙げるほどの課題は見つからなかった。）

## 4. 設計の強み

1. **判定を純な関数へ切り出し、第 1 版を閉包で渡す形**: 「第 2 版が答えたら第 1 版を問わない」（1.5）と「WCG ＋ ビット 1 の組を HDR でない」（5.2）を、ACM の画面の無い機械でも OS を呼ばずに固定できる。`Once` を引数にしたのも、`capture` がスレッドごとに拾う性質と並列の試験を踏まえた正しい判断。
2. **既存の形への忠実さ**: 束縛は指示書に名を足して作り直すだけ（手書きの定義 0・`--check` で確かめる）、倒しの記録は `display_info.rs` の `Once`＋`info!` 1 回の前例どおり、呼び手 `surface_tone.rs` と `MonitorOutput` は不変。変更は 4 ファイルに収まり、依存の増減は 0。

## 5. 判定

**GO**

- 理由: 要件の全項目に設計の受け持ちと試験があり、今のコードと steering の決まり（束縛の非公開の生成物・記録の前置きと段・兄弟の試験・コメントの決まり）に沿っている。課題 1・2 は試験の前提と記録の書き方の詰めで、構造を変えずに設計の討議で決められる。
- 次の段:
  1. 設計の討議（`/kiro-design-discussion hdr-active-color-mode`）で課題 1・2 を決め、design.md に反映する（課題 2 は research.md §12.3・§12.4 の字面と合わせる）。
  2. その後 `/kiro-spec-tasks hdr-active-color-mode` でタスクを作る。
