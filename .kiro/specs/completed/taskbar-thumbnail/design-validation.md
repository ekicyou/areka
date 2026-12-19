# 設計の検証: taskbar-thumbnail

- 調べた日: 2026-12-18（作業木の頭 `fef157a81`）
- 入力: `spec.json`・`requirements.md`・`design.md`・`research.md`・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` の C43 の行）
- 決め: **GO**（議題 2 つを設計の議論で決めてからタスクへ進む）

## 設計の検証の要約

設計は今のコードの型（窓に関数を差す wintf の部品・席の変化の observer・Win32 の呼び出しを trait にして試験で差し替える形・画面の外の描き手）にそのまま乗っていて、要件 1〜7 の全項目を部品と流れに対応づけている。コードと突き合わせた主な主張（下の「コードとの突き合わせ」）はどれも成り立つ。残る心配は、DWM の文書に書かれていない振る舞いに頼る所と、アニメーションの続く間の無効化の回数の 2 つで、どちらも設計の作りを変えずに決められる。

## コードとの突き合わせ

| 設計の主張 | 確かめた所 | 結果 |
|---|---|---|
| World の借用中に来た知らせは `DefWindowProcW` へ渡る。刻みの中の `SetWindowTextW` の `WM_SETTEXT` も既定の手続きで題名が付く | `crates/wintf/src/runtime/wndproc_bridge.rs`（`try_borrow` の失敗で `None`） | 成り立つ。借用中の知らせは起床の旗も立てるので、題名を書いた刻みの後に刻みが 1 回増える（害は無い） |
| presenter から `World::trigger` で知らせを出せ、observer は presenter が World の外に居る間も走る | `apply_show`・`apply_hide` は `&mut World` を受ける（`show.rs` 59 行・`hub.rs` 267 行）。bevy_ecs 0.20.1 の `World::trigger` は `DeferredWorld` で observer をその場で呼び、flush しない | 成り立つ。observer が `ThumbnailWatch` に書くだけなら、席の表から取り出し中の `RuntimeWiring` に触れない |
| 知らせの `window` を presenter が持つ | `PresentTarget.window: Entity`（`target.rs` 75 行） | 成り立つ |
| 表示が替わる・隠れる所は表示成立点と隠す 2 か所 | `last_show =`／`visible =` の書き込みは `show.rs` 152・306・383 行、`hub.rs` 287 行、`visibility.rs` 140 行（`show_target`＝先に `apply_show` を通る）だけ | 成り立つ |
| 縮めて描ける | `render_tree_offscreen(装置, world, root, size, root_transform)`（wintf `ecs/graphics/offscreen.rs`）。`render_plan` は自分用の World を作って描く | 成り立つ。窓の手続きの中で描いても本体の World を借りない |
| 刻みの中で表示の適用の後に `FrameFinalize` が走る | presenter の相は `Update` の `frame_system`（`areka-runtime/src/lib.rs` 764 行）、`FrameFinalize` は刻みの最後 | 成り立つ（3.1 の 0.5 秒は同じ刻みで無効化できる） |
| 選び方・名前・席の降り方 | `orderless_target_seat`（`ghost_seats.rs` 108 行）・`displayed_seat`（`ghost_swap/mod.rs` 58 行）・`forget_seat` は索引から外してから despawn（`areka-placement/src/seat.rs`） | 成り立つ。`FrameFinalize` で選び直すときには索引が新しい |
| 交代モードの隠れは `WindowHidden` で分かる | `WindowHidden` を付け外しするのは `ghost_swap/windows.rs` だけ | 成り立つ |
| C43 のほかの 5 本と触るファイルが重ならない | roadmap の C43 の行。`areka-emo-present` と wintf の `runtime/` を触る spec はほかに無い | 成り立つ |

## 重大な問題（2 件）

🔴 **重大な問題 1**: アニメーションの続く間、縮小図を出していなくても刻みごとに `DwmInvalidateIconicBitmaps` を呼ぶ
**心配**: ThumbnailSync は、縮小図のゴーストの本体側の窓に `ShownPictureChanged` が来た刻みに、毎回無効化を出す。いつも動いているシェル（呼吸・まばたきの続くもの）では、縮小図を誰も見ていない待機の間も、アニメーションのコマの数だけ DWM へ呼び出しが続く。設計は「間引くかは議題にする」と残している（Open Questions）。
**影響**: DWM の文書は「頻繁に呼ぶと性能が落ちる」と書いている。待機の間の仕事を減らしてきた areka で、縮小図を見ていない時間にプロセスをまたぐ呼び出しが増える。要件 3.3 の「出していない間は絵を作らない」は満たすが、その趣旨に沿わない。
**提案**: `ThumbnailWatch` に「前の無効化の後に DWM から絵を求められたか」の bool を 1 つ足す（最初は真）。`answer_thumbnail` で真にし、無効化を出したら偽にする。偽の間は無効化を出さない。DWM は無効化で控えの絵を捨て、縮小図を出しているときだけ求め直すので、見ていない間の呼び出しは 1 回で止まり、見ている間はコマに付いて来る。時間で間引く案（0.5 秒に 1 回など）より遅れが無く、要件 3.1・3.2 とも合う。結合テストに「求めの無い間の変化 3 刻み → 無効化 1 回」を足す。
**対応する要件**: 3.1・3.2・3.3
**根拠**: design.md「ThumbnailSync」・「性能」・「Open Questions / Risks」の無効化の頻度

🔴 **重大な問題 2**: 0×0 で描く面の無い窓に DWM がどう答えるかを、最後の実機の確かめまで確かめない
**心配**: 縮小図の道の全部が、文書に無い DWM の振る舞いに乗っている。⑴ 0×0・`WS_EX_NOREDIRECTIONBITMAP` の窓に属性を立てたとき、`WM_DWMSENDICONICTHUMBNAIL` が来るか、`lParam` の上限がどんな値か（窓の縦横の比から上限を決める作りなら、辺が 0 になりうる）。⑵ 乗算済みの α をそのまま読むか。⑶ `DWMWA_DISALLOW_PEEK` でプレビューが本当に出なくなるか。設計は上限が 0 のとき「渡さない」で戻るので、⑴ が外れると縮小図は黙って空のままになり、記録の `stage = "limit"` だけが残る。
**影響**: 外れたときの直しは、タスクバー用の窓の大きさ（`taskbar-button` の持ち物）に及ぶ。実装を全部終えた後の実機の確かめ（7.2）で初めて分かると、作り直しが大きい。
**提案**: タスクの最初に、窓に 3 つの属性を立て、`WM_DWMSENDICONICTHUMBNAIL` の `lParam` と単色の絵の見え方（α の縁・プレビューの有無）を記録だけで確かめる小さな確かめを置く。上限の辺が 0 のときの扱い（窓の大きさを変えるなら `taskbar-button` と分け合う形）を、設計の議論で先に 1 つ決めておく。
**対応する要件**: 1.1・1.4・5.1・5.2・6.1
**根拠**: design.md「ThumbnailAnswer」の手順 2・「実機の確かめ」・「Open Questions / Risks」の α と 0×0 の窓

## 設計の良い所

- **既存の型への乗り方が素直**: wintf は関数を差す口だけで DWM を知らず、presenter は「替わった」と「収めて描く」の 2 つの口だけを足し、選び方と Win32 の呼び出しは本体に置いている。依存の向きと `Cargo.toml` を変えず、C43 のほかの spec と触るファイルも重ならない。
- **プッシュと、求めへのその場の答えの組み合わせ**: 絵を描くのは DWM が求めたときだけ、変化は表示成立点から押し出し、刻みに 1 回へまとめる。毎フレームの比べも 1 フレームの遅れも無く、steering の決まり（GPU で描く・変わった時点が分かるならプッシュ）に合う。純関数（`fit_within`・`decide_picture`・`thumbnail_title`）と代役の `ThumbnailCalls` で、要件 7.1 の決定論テストの的もはっきりしている。

## 最終の判断

- **決め**: GO
- **理由**: 今の作りとぶつかる所は無く、全要件に部品と試験の道がある。2 つの問題はどちらも作りを変えずに、bool 1 つの足しとタスクの並べ方で片づく。
- **次の手**:
  1. 設計の議論（`/kiro-design-discussion taskbar-thumbnail`）で、問題 1 の無効化の門と、問題 2 の上限が 0 のときの扱いを決め、`design.md` に書く。
  2. `/kiro-spec-tasks taskbar-thumbnail` で、DWM の振る舞いの小さな確かめを最初のタスクに置く。
