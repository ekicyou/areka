# Implementation Plan

- [x] 1. 第 2 版の定義を束縛の作り直しで取り込む
  - 束縛の指示書に、色の出し方の型・第 2 版の問いの型の番号（単独の行と、問いの型の括弧の中の両方）・第 2 版の構造体の 3 つの名を、今の並び（名の辞書順）に足す
  - 束縛の生成の道具を表示の構成の指示書で走らせて生成物を作り直し、手では直さない
  - 生成物の差分が足すだけ（色の出し方の型と SDR・WCG・HDR の 3 値・型の番号 15・36 バイトの第 2 版の構造体とその共用体・ビット欄の読み書き）で、今ある行が動いていない
  - 生成の道具の `--check` が `no drift` を返し、`git diff --stat` にどの `Cargo.toml`・`Cargo.lock` も出ない
  - _Dispatch: mechanical — 指示書に足す名と作り直しのコマンドを設計が与える_
  - _Requirements: 4.1, 4.2, 4.3_

- [x] 2. 「HDR か」を第 2 版の色の出し方で決める
- [x] 2.1 判定を純な関数に切り出し、記録を出す
  - 第 2 版が答えたら色の出し方が HDR のときだけ「HDR である」とし、WCG・SDR・知らない値は「HDR でない」として第 1 版の読みを呼ばない
  - 第 2 版を断られたら（返り値の種類を問わず）、渡された `Once` で初めての倒しのときだけ `[display_config] advanced color info 2 refused` の `info!` を返り値の番号の欄 `status` つきで出し、第 1 版のビット欄のビット 1 だけで決める。第 1 版の読みの失敗はそのまま返す
  - 判定のたびに `[display_config] hdr decided` の `debug!` を、第 2 版の枝（`color_info = "v2"`・生の数の `active_color_mode`・`hdr`）と第 1 版の枝（`color_info = "v1"`・`hdr`）の 2 つの呼び所で出す
  - OS を呼ばずに決まる非公開の関数として在り、`cargo check -p wintf --lib --tests` が通る（呼び手は 2.2 で付くので、この段の未使用の警告は 2.2 で消える）
  - _Depends: 1_
  - _Dispatch: standard — 設計が形を与えるが分かれ道と記録の新しい論理を書く_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 2.1, 2.2, 2.3, 2.5_
- [x] 2.2 画面の読みを第 2 版の問いに替え、判定へ渡す
  - 合った経路の対象に第 2 版（型の番号 15・第 2 版の構造体の大きさ）を問い、返り値が成功なら色の出し方、それ以外なら返り値を判定へ渡す。今の第 1 版の問いは閉包に入れて渡し、第 2 版が答えたときは問わない
  - 倒しの記録を 1 回に抑える `Once` は読みの中の `static` 1 つ。結果も「第 2 版が使えない」ことも覚えず、読むたびに問い直す
  - SDR の白の明るさの問いと換算・経路探し・「見つからない」の失敗・返す形・公開の口は今のまま。新しい `unsafe` の呼び出しに `// SAFETY:` が付く
  - 読みが第 2 版で「HDR か」を決め、`cargo check -p wintf --lib --tests` が警告を増やさずに通る
  - _Dispatch: standard — 問いの差し替えと閉包での配線を書く_
  - _Requirements: 1.5, 2.1, 2.4, 3.1, 3.2, 3.3, 3.4, 3.5_

- [x] 3. 判定の試験を足す
- [x] 3.1 判定の分かれ道を OS を呼ばずに固定する
  - 設計の試験の節の 7 本（色の出し方 HDR／WCG とビット 1 の組／SDR／知らない値、断られて第 1 版のビット欄で決まる組、断られて第 1 版も失敗、倒しの記録が 1 回だけで `status` が 87・第 2 版が答えたら 0 件）を兄弟の試験のファイルに足す。閉包が呼ばれたかは旗で確かめ、記録は `log-capture-kit` の `capture` で数える
  - 今ある 5 本は残す。試験の名は振る舞いで付け、spec や要件の番号を入れない
  - `cargo test -p wintf --lib display_config` で足した 7 本と今の 5 本が通る
  - _Dispatch: mechanical — 試験の名と期待の値を設計が与える_
  - _Requirements: 5.1, 5.2, 1.1, 1.2, 1.3, 1.4, 1.5, 2.1, 2.2, 2.3, 2.5_
- [x] 3.2 主画面が第 2 版に答えることを実機の試験で確かめる
  - `capture` の中で主画面を読み、`hdr decided` の記録の `color_info` を見る。期待は試験の中で `RtlGetVersion` で読んだ build で決め、26100 以上なら `v2`、それより下なら `v1`。古い build でも飛ばさない
  - 本番の読みは build で分けない。build を読むのは試験の中だけで、`display_info` の非公開の関数は使わない
  - この機械（build 26300）で `color_info` が `v2` と出て試験が通り、今ある実機の試験 2 本も通る
  - _Depends: 2.2_
  - _Dispatch: standard — 記録の欄を拾って build で期待を分ける試験を新しく組む_
  - _Requirements: 5.3, 3.3_

- [x] 4. 全体を確かめ、実機の手順と照らす
  - `cargo test -p wintf` が全部通り、`cargo check -p wintf --lib --tests` の警告が変更の前より増えていない
  - 生成の道具の `--check` が `no drift`、`git diff --stat` にどの `Cargo.toml`・`Cargo.lock` も無い
  - `research.md` §12 の「見る所」の記録の文言と欄の名（`hdr decided`・`color_info`・`active_color_mode`・`advanced color info 2 refused`・`status`）が実装の記録と一字一句合う。違えば §12 を実装に合わせ直す
  - ACM の SDR の画面での実機の確かめは済んでいないことを完了の妨げにせず、手順が §12 に残っている
  - _Dispatch: mechanical — 走らせるコマンドと照らす字面を設計が与える_
  - _Requirements: 3.5, 4.2, 4.3, 5.3, 5.4, 6.1, 6.2, 6.3_

## Implementation Notes
- 判定の試験 7 本は 2.1 で、実機の試験 `primary_monitor_answers_color_info_2` は 2.2 で先に入り、それぞれのレビューで設計の試験の節どおりと確かめたので、3.1・3.2 は試験の走り（13 本緑）を根拠に済みとした。
- 完了時にその場で解決: research.md §12 の `color_info=v2`・`color_info=v1` を、記録の文字列の実際の形（文字列の値は引用符付き）に合わせて `color_info="v2"`・`color_info="v1"` に直した。
