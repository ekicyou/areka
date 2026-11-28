# 設計の検証: ghost-alias-file

- 対象: `.kiro/specs/ghost-alias-file/design.md`（`requirements.md`・`research.md`・steering の `product.md`・`tech.md`・`structure.md`・`roadmap.md` の C29 の約束と突き合わせ）
- 日付: 2026-11-28
- 進め方: `kiro-validate-design`（分析 → 重大な指摘 → 強み → GO/NO-GO）。対話なしで判定した。

## 設計の検証のまとめ

今の部品（`parse_all` → fold の `AliasMap` → `SurfaceResolver`）を広げ、解く規則を `SurfaceResolver::resolve` の 1 か所に集める形で、要件 1〜7 の全部の項目に部品と檻が当たっている。コードと突き合わせた行番号・呼び手（seriko `actor.rs` 791・`looper_trigger.rs` 202・emo-text `actor.rs` 204・`lookahead.rs` 30/35/118/180/231・`SkinLookup` の実装 2 つ・`shell_target.rs` 941 行・`split_scope` の規則）はどれも合っている。ただし、解いた後の番号を `\s[番号]` の合図として送り直す呼び手が 1 つ漏れていて、数字の別名を先に引く新しい規則のもとで面が変わる。この 1 点を設計で決めれば実装へ進める。

## 重大な指摘

### 🔴 重大な指摘 1: ゴーストの読み直しで、解いた後の面の番号がもう一度別名で解かれる

- **問題**: `crates/areka-runtime/src/shell_carry.rs` の `emit_shows`（346〜357 行目）は、控えた「表示中の面の番号」と、無いときの descript の既定の面を、`CueCommand::Emote { key: id.to_string() }`＝台本の `\s[番号]` と同じ合図で新しい seriko へ送る。今は数字の鍵が別名を引かないので害が無い。本設計の規則（数字でも別名が先・3.1）では、この番号がもう一度キャラクターの別名で解かれる。設計の CallSiteWiring の表・File Structure Plan・research.md のどれにもこの呼び手が無い。
- **影響**: emo2 の相方は descript に `defaultsurface` が無く、番号 10 の既定の面で出ることがある（research.md 303 行目）。その状態でゴーストを読み直すと、`\1\s[10]` が送り直されて面 2110 に変わる。読み直しの前後で姿が変わり、「既定の面は番号のまま使う」（Non-Goals・Open Questions 5）とも食い違う。別名の先が別の別名の鍵だと、読み直すたびに面が進む。
- **提案**: 読み直しで送り直す面は「解いた後の番号」として、別名を通さずに seriko へ届く形にする（例: 解いた後の番号を運ぶ合図を足す・seriko の状態へ直接戻す、など）。または、SSP の読み直しの振る舞いを測ってから決める。どちらにしても CallSiteWiring の表に `shell_carry.rs` の行を足す。emo2 の相方を面 10 で控えて読み直しても面 10 のままであること（別名を通したら 2110 で赤）を確かめる檻を Testing Strategy に足す。`settle.rs` 68〜100 行目も番号を合図で送るが、解決器が空なので影響は無いことを注記する。
- **追跡**: 3.1・3.3、5.1、5.3（無い面の扱いを変えない）、Non-Goals の「既定の面は番号のまま」
- **根拠**: design.md「呼ぶ所（CallSiteWiring）」の表・「System Flows／面の指定を解く規則」・Open Questions 5

### 🔴 重大な指摘 2: 同じウェーブ（C29）の席との重なりの着地の順が決まっていない

- **問題**: 本設計は、emo-text の `src/actor.rs`（`SurfaceKeyResolver` の型）・`src/lookahead.rs`・テストの閉包 6 ファイル、emo-compose の `log_firing_tests.rs`・`plan_test_support.rs` に触る。`src/actor.rs` は roadmap.md の C29 の行で `balloon-text-visual-tree`（①）の触るファイルに挙がっていて、`log_firing_tests.rs` は `draw-methods-blend`（②）の触るファイル。ウェーブの約束 ⑶ で本 spec の触るファイルとして挙げたのは `shell/{decode,model}.rs`・`shell_target.rs`・emo-compose の `{world,fold}.rs`・seriko の `{resolve,skin_facts}.rs`・runtime の `{assets,shell_box_assets}.rs` だけで、emo-text は入っていない。設計は Open Questions 1 で「進行役が相手のセッションと着地の順を決める」と仮定しているだけ。
- **影響**: 閉包に話し手を渡すのは 5.1（3 つの道で同じ答え）に要る本質の変更で、避けられない（開発者の方針「並走の約束を理由に回避の形へ逃げない・膨らむなら他セッションと調整」に沿う）。順を決めないままタスクにすると、先に着いた方の上で型の 1 行と 10 か所前後の閉包の引数を合わせ直すことになり、`balloon-text-visual-tree` が `actor.rs` の同じ所を動かしていればぶつかる。
- **提案**: 設計の討議で、⑴ `balloon-text-visual-tree` と `draw-methods-blend` のどちらの後に乗るか（または先に着いて相手に乗せ直してもらうか）を決め、⑵ その順と「乗せ直しで直す所」（型の 1 行・`lookahead.rs` の 5 行・閉包の引数の一覧）を design.md の Migration Strategy に書き、⑶ 相手のセッションへ触るファイルを知らせる。タスクの段では、乗せ直しを独立したタスクに切る。
- **追跡**: 5.1、Boundary Context の Adjacent expectations（同じウェーブの約束）
- **根拠**: design.md「Modified Files／areka-emo-text」・「Migration Strategy」・Open Questions 1、roadmap.md C29 の行の「同じウェーブの約束」

### 🔴 重大な指摘 3: 承認済みの要件 1.5・7.1 の意味を設計の仮定で狭めている

- **問題**: 要件 1.5 は「`alias.txt` が開けない、**または文字を読めない**」ときに warn で続けると定め、7.1 は「`alias.txt` が読めない」場合をテストで固定するとしている。設計は「`charset::decode` は失敗しないので文字を読めないは起きない」として、1.5 を I/O の失敗だけに狭め、テストも「`alias.txt` がフォルダ（開けない）」に置き換えた（Open Questions 4）。要件の文書は直していない。
- **影響**: 要件の文面と設計・テストがずれたまま実装に入ると、検証の段（`/kiro-validate-impl`）で 1.5 の「文字を読めない」が満たされていないと読まれる。文字の置き換え（化けたバイト）を記録しない決めは、§8 に書く areka の決め（6.3）にも入っていない。
- **提案**: 設計の討議で Open Questions 4 を確定し、確定したら requirements.md の 1.5（「文字を読めない」を外すか「置き換えは記録しない」と書く）・7.1 の「読めない」の書き方・6.3 の §8 の決めの並びを同じ変更で揃える。あわせて Open Questions 3（番号の並びが空の別名を飛ばす）も §8 の表に載っているので、同じ機会に確定する。
- **追跡**: 1.3・1.5・6.3・7.1
- **根拠**: design.md「AliasFileLoader」の Responsibilities・「Error Handling」・Open Questions 3・4

## 設計の強み

1. **解く規則が 1 か所で、3 つの道が同じ材料を使う**: `-1` → キャラクターの別名 → 面の名前 → 番号 → 解けない、の順を `SurfaceResolver::resolve` だけが持ち、再生・文字の層・strict と `check_script` が同じ `alias_snapshot()`（`SurfaceKeys`）から作った解決器を通る。`SkinLookup` に既定の実装を足さず引数を変えてコンパイルで全部の実装を直させる決めや、スコープを受けない `resolve(key)` を残さない決めは、「話し手を渡し忘れて共通の答えが黙って返る」道を型で塞いでいる。
2. **測った事実と areka の決めを分け、変わる期待を先に洗い出している**: SSP/2.9.38 で測った点（数字の別名が先・キャラクターごとの表・`alias.txt`）と、検体が無くて決めた点（`alias.txt` と `surfaces.txt` の勝ち負け・`name` の細目・鍵 `-1`）を §8 の表で分けている。emo2 の相方が面 10 → 2110 に変わることで期待が動くテストを、ファイルと行まで挙げている（`regression.rs`・`resolve.rs`・`assets_tests.rs`・`spine_conformance_script.rs`）。`alias.txt` を `surfaces.txt` の定義の前へ差し込み、今の後勝ちの畳みで「名前ごとに混ぜ・同じ名前は `surfaces.txt` が勝つ」を新しい規則なしに実現する形も、今の構造に沿っていて小さい。

## そのほかの気付き（重大ではない）

- `crates/areka-seriko/src/skin_facts_tests.rs` 68 行目の `f.resolve_surface("笑顔")` が Modified Files に無い（コンパイルが示すので害は無い）。
- 鍵は不透明な文字列なので、`\s[09]` は別名 `9` に当たらず番号 9 になる（今は 9）。SSP の振る舞いは測っていない。数字の綴りの揺れを areka の決めとして §8 に 1 行足すとよい。

## 最終の判定

- **判定: GO（条件つき）**
- **理由**: 層と依存の向きは今のまま、規則は 1 か所に集まり、要件の全項目に部品と檻が当たっていて、実装の道ははっきりしている。重大な指摘 1 は呼び手 1 つの漏れで、設計の討議で送り直しの扱いを決めて表と檻を足せば閉じる。指摘 2・3 は進め方と文面の揃えで、設計の作り直しは要らない。
- **次の手**:
  1. `/kiro-design-discussion ghost-alias-file` で上の 3 つを議題にし、指摘 1 の送り直しの形・指摘 2 の着地の順・指摘 3 の要件の文面を決めて design.md（と要るなら requirements.md）に反映する。
  2. その後 `/kiro-spec-tasks ghost-alias-file` でタスクを作る（乗せ直しは独立したタスクに切る）。
