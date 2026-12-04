# 設計の検証: shiori4-com-retire

> 検証日 2026-12-04・本ブランチ（main `d16eee65` の上・design.md は `c0d7ba2ec`）。対話なしで実施した（議題は設計討議へ渡す）。
> 読んだもの: `spec.json`・`requirements.md`・`design.md`（`research.md` は design.md が引く案 A の所だけを前提とし、読み直していない）、steering（`structure.md`・`tech.md`・`roadmap.md` の当該行）、下の「コードで確かめたこと」に挙げたファイル。

## 設計の検証の要約

撤去の範囲・依存の整理・試験の引き継ぎが、実物のコードと突き合わせても成り立つ。引き継ぎの表に挙がる後継の試験の名前は全部実在し、`areka-ghost` から外す 4 依存は消すコードだけが使っている。直すべきことは、要件の字面のぶつかり 1 件と、凍結ファイルのバイトを守る仕掛けの弱さ・steering の直し方の曖昧さで、どれも設計討議で決めれば済む。アーキテクチャの食い違いは無い。

## コードで確かめたこと

| 確かめたこと | 結果 |
|---|---|
| `ScriptedShioriBackend` で emo2 の挨拶の I1・I2 を `ShioriWiring::Custom` から回せるか | 回せる。台本に無い `OnTranslate` の GET には既定で 204 を返し、それ以外の台本に無い GET・NOTIFY・unload は panic する（`spine_e2e_test.rs` の `impl ShioriBackend for ScriptedShioriBackend`）。今の I2 の交信の期待 7 件（OnInitialize → username(204) → OnFirstBoot(Value) → OnTranslate(204) → basewareversion → OnClose → Unload(Clean)）は、設計の台本と一致する。`Recorder::new` は `B: ShioriBackend` を取るので `BoxedBackend` は要らない（`recorder.rs`）。`status()` は `Recorder` が記録しない |
| `areka-ghost` から外す依存が消すコードだけのものか | そう。`shiori_abi`・`windows`・`windows_core` を名指すのは `shiori_inproc*.rs` と `runtime_tests.rs` の InProc の試験だけ。`shiori4_testdll` を名指すのは `shiori_inproc*`・`inproc_e2e_test.rs`・`inproc_fixture.rs` だけ。`Win32_System_Diagnostics_Debug` を使う残りのクレート（`areka-shiori-host`）は自分の `Cargo.toml` でこの feature を持つので、feature の統合が崩れない |
| 移す `OnFirstBoot.txt` が CRLF か | CRLF。index も作業コピーも `i/crlf w/crlf attr/-text`（`crates/shiori4-testdll/.gitattributes` の `snapshots/*.txt -text`）。末尾は `\r\n\r\n` で、`reconstruct_envelope` の Value の出力と同じ形 |
| `doc/shiori/fragments/` を読むコードが残らないか | 無い。名指すのは `doc_tree_guard_test.rs`（例外の表の 1 列目だけを見る見本の文字列）と `ukadoc-survey` の `resolve.rs` の説明文だけ。`doc/README.md` の 3 列目を直しても試験は壊れない |
| 引き継ぎの表の後継の試験が実在するか | 19 個の名前を検索し、全部実在した（`unselectable_dll_fails_at_selection_with_skip_warnings`・`select_skips_non_pe`・`a_missing_dll_acks_0_and_the_open_failure_is_logged`・`helper_load_dir_is_absolute_backslashed_with_one_trailing_separator`・`map_get_reply_carries_the_raw_security_level`・`shiori4_v4_ghost_boots_greets_and_shuts_down_through_the_real_helper` ほか） |
| V4 の検索の当たりが File Structure Plan の直す先に収まるか | 収まる。今の当たりは 22 ファイルで、全部が「消す」「直す」の並びにある。`roadmap.md` の当たり 10 行は、設計の言う計画の行 5 つ（108・112・255・325・352）と直す行 5 つ（184・477・478・1504・1530） |
| 道具（`tools/`）が消すクレートを名指していないか | 名指していない（`tools/perf` の `inproc` は別の意味の Python のファイル名） |

## 重要な問題（3 件）

🔴 **重要な問題 1**: 要件 5.5 の括弧書きと要件 7.3 の字面がぶつかる（設計の前提 A1）
**問題**: 要件 5.5 は「ukadoc-survey の入力の `doc/ukadoc-coverage/` に触らないことで満たす」と書くが、要件 7.3 と設計の C8 は同じ `doc/ukadoc-coverage/ledger/assets.toml`・`shiori.toml` の `note` を直す。設計は「`note` は読んで書き戻すだけで判定に使わないので結果は同じ」と読んで進めている。
**影響**: 実装の検証と `/kiro-complete` の DoD は要件を字面で照らすので、5.5 の括弧を満たさない、という指摘が残る。
**推奨**: 設計討議で要件 5.5 の括弧を「台帳の `note` の文のほかは触らない（`note` は判定に使わない）」へ直し、タスクの生成の前に requirements.md へ入れる。V6 はそのまま残す。
**対応する要件**: 5.5・7.3
**根拠**: design.md「Open Questions / Risks」A1・「C8 文書と注記の掃除」・「検証フック」V6

🔴 **重要な問題 2**: 凍結した `OnFirstBoot.txt` のバイトが変わっても試験が気付かない
**問題**: 設計は「バイトは変えない」とし、新しい置き場に `.gitattributes`（`*.txt -text`）を置く。一方でリポジトリの根の `.gitattributes` は `* text=auto eol=lf` で、段 1 は「写しを置く」。写しを `git add` するときにまだ新しい `.gitattributes` が無ければ、CRLF は index で LF に変わる。道具の書き込みで LF になる場合も同じ。読む側（`str::lines`）も、足す純関数の試験（行末を LF にそろえて比べる）も行末を問わないので、CRLF が失われても全部緑のまま通る。
**影響**: 要件 4.2 の拠り所（実機で採った応答を「そのまま drop-in」できる形）が、黙って崩れうる。今は `shiori4-testdll` の CRLF の正規化と `assert_no_lone_lf` がこれを固めているが、どちらも消える（引き継ぎの表の行 15）。
**推奨**: (a) 足す純関数の試験は行末をそろえず、`reconstruct_envelope(&ExchangeOutcome::Value(..))` と `FROZEN_ONFIRSTBOOT` をバイトのまま比べる（`reconstruct_envelope` は CRLF を出すので、これで CRLF も固まる）。(b) 移す手順を「新しい `snapshots/.gitattributes` を先に置く → 元のバイトを `git show HEAD:<元のパス>` か `cp` で写す → `git ls-files --eol` が `i/crlf` であることを確かめる」と書く。
**対応する要件**: 4.2・3.6
**根拠**: design.md「C3 emo2 の挨拶の資料」（行末に依らずに読む）・「C5 採取の道具の拠り所」（行末を LF にそろえて一致）・「Migration Strategy」段 1・「危険」の最後の項

🔴 **重要な問題 3**: `structure.md` の「Test DLL Fixture Crates」の直し方が、残るクレートの記述まで消すように読める
**問題**: File Structure Plan は「『Test DLL Fixture Crates』の見出しと Location と `shiori4-testdll` の項を外す」と書く。実物のこの節（`structure.md` 448 行〜）は、残る `areka-shiori-testdll`・`areka-shiori-testdll-loadu` の項も持っている。見出しと Location を丸ごと外すと、残るクレートの項が見出しの無い所に取り残されるか、一緒に消される。
**影響**: steering は以後の spec の前提として読まれる。今あるクレートの記述が消えると、要件 7.3 の「今の作りを述べる」が逆向きに崩れる。
**推奨**: 「見出しの括弧と Location から `shiori4-testdll` だけを外し、`shiori4-testdll` の項を消す。`areka-shiori-testdll`・`-loadu` の項は残す」と書き直す。同じく 433 行の「SHIORI ABI Crate」の節を外したとき、444 行の試験用 DLL の並び（v4 を含む）が残ることも確かめる。
**対応する要件**: 7.3
**根拠**: design.md「File Structure Plan」の「Modified Files（文書）」の `.kiro/steering/structure.md` の行

## 補足（軽微・討議で触れれば足りる）

- `_shared.toml` の `[meta]` は `high_rate_safe = true` と「高レート通信余地（D6）を阻害しない封筒設計である旨を宣言する」の文を持つ。この根拠だった `[envelope]` の `batch = true` が消える。要件 5.3 が求めるのは COM と UTF-16 の文だけなので必須ではないが、討議で「この文も v4 の封筒に合わせて直すか」を一言決めておくと、読む人が迷わない。
- 前提 A3（要件 3.4 の「起動の失敗」を、本番の `boot()` を通す e2e でなく、選び分け・helper の単体・spine の S2 の組み合わせで固まっているとみなす）は、今の振る舞い（接続の失敗は kanade の Fault に倒れ、`boot()` は Err を返さない）と合っており妥当。討議では確認だけでよい。

## 設計の強み

1. **引き継ぎの表が実物に基づいている**: 消す試験の 16 行それぞれに、後継の試験の名前・「引き継がない」の理由・足す試験が書いてある。後継の名前はどれも実在するので、要件 3.1・3.7 の「消す前に確かめる」がそのまま実装の手順になる。穴だった emo2 の挨拶の全順序だけを、今ある `ScriptedShioriBackend`・`Recorder` で埋め、新しい偽物を作らないのも小さく済んでいる。
2. **境界と依存の整理が正確**: 外す 4 依存が消すコードだけのものであることと、feature の統合が崩れないことが実物で確かめられた。workspace の `Cargo.toml`・`multi-ghost-runtime` のファイル・`v4_inproc.rs` に触らない線引きも、検証フック V1〜V6 で機械的に確かめられる形になっている。

## 最終判断

**判断**: GO
**理由**: アーキテクチャの食い違いは無く、撤去の範囲・試験の引き継ぎ・依存の整理は実物のコードで裏付けられた。重要な問題 3 件は、どれも要件の字面の 1 か所・試験の比べ方と移す手順・steering の直し方の書き方で、設計の形を変えずに直せる。
**次の手順**:
1. 設計討議（`/kiro-design-discussion shiori4-com-retire`）で上の 3 件を議題にし、要件 5.5 の括弧と design.md の C3・C5・Migration の段 1・`structure.md` の行を直す。
2. 直した後に `/kiro-spec-tasks shiori4-com-retire` でタスクを作る。
