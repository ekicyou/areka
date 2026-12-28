# 設計の検証: flele-wma-decode

- 日付: 2026-12-28（ブランチの先頭 `78ace79a4`）
- 見たもの: `requirements.md`・`design.md`・`research.md`、`crates/flele/`・`crates/tool-bindings/`・`crates/log-capture-kit/tests/` のコード、steering の `tech.md`・`structure.md`
- 印: **〔測〕** は、`research.md` の測定に使ったプログラムをこの機械で走らせて確かめたこと。**〔読〕** はコードを読んで確かめたこと。**〔推測〕** は確かめていないこと。

## まとめ

判定は **GO**。ただし、下の重大な問題 2 件は、タスクを作る前に `design.md` を直す。どちらも 1〜2 か所の直しで済み、構成は変わらない。

設計は今の `Reader` の口に収まっていて、`stream/` と `engine/` を変えずに済む。シーク・ループ・失敗の扱いは、今の `BlockMaker` の動きと合っている〔読〕。

## 重大な問題

### 🔴 問題 1: 音声が遅れて始まる正常なファイルを「途中で切れた」と判定する

- **内容**: 途中で切れた判定の条件は `header_time − position の時間 ≥ 1 秒` である。`position` は最初のサンプルを 0 として数えるが、ヘッダーの時間は最初のサンプルの時刻（`origin`）の分も含む。`origin` が 1 秒以上あると、最後まで読めたファイルでも条件を満たす。
- **測った結果**〔測〕: 20 秒の `wmav2` を、`ffmpeg` の `-c copy` で開始の時刻だけずらした。

  | ファイル | ヘッダーの時間 | `origin` | 読めた音声 | 設計の式 | `origin` も引いた値 |
  |---|---|---|---|---|---|
  | ずらさない | 20.015 秒 | 0.046 秒 | 19.969 秒 | 0.046 秒 | 約 0 秒 |
  | 2 秒ずらす | 22.015 秒 | 2.046 秒 | 19.969 秒 | **2.046 秒（失敗になる）** | 約 0 秒 |
  | `-ss 7 -copyts` で前を切る | 20.015 秒 | 6.733 秒 | 13.282 秒 | **6.733 秒（失敗になる）** | 約 0 秒 |

- **影響**: 前を切り取った曲や、開始をずらして作った曲が、最後まで鳴った後に「失敗（途中で読めなくなった）」になる。全体のループでは、1 周目の終わりで止まる。要件 3.7 は「音声がヘッダーの時間より 1 秒以上手前で終わったとき」と書いているので、これらは失敗にしてはいけない。
- **直し方**: 条件を `header_time − (origin + position の時間) ≥ 1 秒` に変える。最初のサンプルが無いときは `origin` が 0 なので、ヘッダーだけのファイルの扱いは変わらない。`origin` が 1 秒以上のファイルのテストを足す。検体を増やしたくなければ、式を純粋な関数にして、数だけで確かめる。
- **関わる要件**: 3.7・2.7・1.1
- **根拠**: `design.md`「途中で切れた判定」（`header_time − position の時間 ≥ 1 秒`）、「番号の決め方」の 1

### 🔴 問題 2: 指示書を足すと、触らないと決めたクレートのテストが必ず落ちる

- **内容**: `crates/log-capture-kit/tests/workspace_scan/mod.rs:56` は、`crates/` の下に束縛を出す指示書の数を `GENERATED_BINDINGS_COUNT = 35` と直に書いている。`workspace_scan_test.rs:566` は、この数と実際の数を比べる。今の指示書はちょうど 35 枚なので、`flele.wma.txt` を足すと 36 枚になる〔読〕。
- **影響**: `cargo test -p log-capture-kit` と全体テストが落ちる。設計の「触る場所」と `requirements.md` の「Adjacent expectations」は、触る所を `crates/flele/` と `crates/tool-bindings/src/` の 2 ファイルに限っている。このままでは、実装係は約束を破るか、テストを落としたままにするしかない。設計の「確かめる命令」にもこのテストが無いので、`/kiro-complete` の全体テストまで気づけない。
- **直し方**: `workspace_scan/mod.rs` の数を 36 に直すことを、`design.md` の「触る場所」と「Modified Files」、`requirements.md` の「Adjacent expectations」に足す。「確かめる命令」に `cargo test -p log-capture-kit` を足す。
- **関わる要件**: Boundary Context の Adjacent expectations・4.5
- **根拠**: `design.md`「Allowed Dependencies」・「Modified Files」・「確かめる命令」

## 良い点

- **止まる問題を先に見つけて避けている**。読んだ後の `IMFSourceReader` で位置を移すと、`ReadSample` が返らなくなることがある。設計は、測定でこれを見つけ、シークのたびに読み手を作り直す形にした。番号に確信が持てないときは先頭から読み直す。開始をずらしたファイル 3 つでも、621 回のシークのすべてで値がビット単位で一致した〔測〕。
- **今の口を変えずに収めている**。`length: None` と `loop_tags: None` を返すだけで、終わりより後ろへのシーク・区間を省いたループ・終わりの知らせは今のコードが扱う〔読〕。欄の順番（`source` が先頭、`_session` が最後）も、読み手 → `MFShutdown` → COM の順に合っている。

## 小さな問題

1. **指示書の `IMFMediaType`**: 型の名前だけで書くと、使わないメソッド（`GetMajorType`・`IsEqual` など 5 つ）が生成され、`dead_code` の警告が出る〔測〕。`tech.md` は警告 0 を求めている。この行を消しても、`GetCurrentMediaType` の引数として型は入り、組み立ても通る〔測〕。
2. **開始の遅いファイルのシークは遅い**: `origin` が大きいと、`SetCurrentPosition` が指定より後ろへ着きやすい。207 回のうち先頭からの読み直しになったのは、2 秒ずらしたファイルで 74 回、5 秒ずらしたファイルで 148 回だった〔測〕。位置は正しいが、長い曲ではループの戻りで音が途切れることがある〔推測〕。README の「途切れる場合がある」の条件（6.6）に、開始の遅い Standard と Professional も足す。
3. **`open_with` の中の順番**: 欄の順番は、作り終えた後にしか効かない。開く途中で失敗したときも同じ順に捨てるように、`Session` を `source` より前の変数に置くと書いておく。`Session` は、`MFStartup` が成功した後にだけ作る。
4. **`FileStream` の空のポインター**: `Read` の `pcbRead` と `Seek` の `plibNewPosition` は、空で呼んでよい引数である。書く前に空かどうかを見ることを書いておく。
5. **半端なバイト数**: MF のバッファーの長さが「4 バイト × チャンネルの数」で割り切れないとき、今の symphonia の `read` と同じ書き方では、残りが 1 フレームに満たず無限にくり返す。端数を捨てるか、`ReadError` にすることを決めておく。MF がそう返すことは確かめていない〔推測〕。
6. **README の License の節**: 「The file formats are read with symphonia」は、WMA には当てはまらなくなる。「README」の節の一覧に足す。

## 確かめていないこと

- N エディション、DRM つき、Lossless、可変ビットレートの WMA、arm64。
- `ReadSample` が止まらないことの長い時間の走り。`research.md` の結果をそのまま使った。
- 設計どおりのコードの組み立て。確かめたのは、測定用のプログラムと今のコードである。

## 次の手順

1. 設計の討議で、問題 1 と 2 を `design.md`（問題 2 は `requirements.md` も）に反映する。
2. 小さな問題 1〜6 は、推奨のとおりに直せば、改めて検証する必要は無い。
3. `/kiro-spec-tasks flele-wma-decode` でタスクを作る。
