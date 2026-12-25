# 小物ツールの聞き取り（2026-12-25）

動いていた 9 つのセッションに、困った事実を元に欲しい道具を 3 つまで聞いた。全部から返事が来た。これに `reactor-compact-text` の分を足して、重なりをまとめた。行き先は、A が `real-run-parts`、B が `impl-check-tools`、C が `roadmap-tools`、D がぱすた開発のセッション（ghost_dev のリポジトリ）。A と D のどれを作るかは決まっていない。

実物の写しは `samples/` に在る。座標・検体・机の id は決め打ちなので、そのままでは回さない。

## A. 実機の試験の部品（`real-run-parts` の候補）

| 道具 | 望んだセッション | 困った事実 | 実物 |
|---|---|---|---|
| 机を取り、帯を出し、1 本走らせ、成否によらず帯を消して机を返す包み | surface-overflow-draw・reactor-compact-text | 帯なしで 3 回走らせた。もう 1 つは、走らせる前に開発者が気付いた | `surface-overflow-draw-desk.sh`・`with-banner.ps1` |
| 安全なマウス操作（押す前に自分の窓かを確かめる・画面の無い所を通らずに引く・ファイルを落とす・受け手の窓を置く） | surface-overflow-draw・reactor-compact-text・ぱすた開発 | `tools/mouse-input.ps1` に無く、2 つのセッションが別々に書いた。通り道の誤りとカーソルの動かし損ねで、走りが 2 本止まった | `reactor-compact-text-lib.ps1`・`surface-overflow-draw-m7.ps1` |
| 検体の立ち上げから片付けまで（使い捨ての置き場・記録の読み取り・行儀のよい終了） | reactor-compact-text | 測りのたびに書き直す | `reactor-compact-text-lib.ps1` |
| 2 枚目の画面の拡大率を控え、変え、戻し、読み戻す | reactor-compact-text | 手で戻すと忘れうる | `reactor-compact-text-lib.ps1` |
| 画面全体を覆い、時間が来たら閉じる窓（全画面のゲームの代わり） | raise-on-talk | その spec の実機の確かめで作って使った（枠の無い全画面・最大化・普通の 3 種。Esc か秒数で閉じる）。困った事実は、拡大率の割り忘れと窓の取り違えで 1 回走り直したこと | `raise-on-talk-window.py`（`w32.py` を読む。クリック・前面の切り替え・タスクバーの切り替え・子プロセスの後始末も `w32.py` に在る） |
| 画面の更新を 1 コマずつ受け取り、印の位置と読み落としを記録する見張り | surface-overflow-draw | 画面の写しの形式が途中で変わって見張りが落ち、1 回走り直した | その spec の `crates/pilot/examples/pilot-window-overflow/frames.rs`（写していない） |
| タスクバーか指定の矩形を DPI に合わせて撮る | msix-package-build | 使い捨てで 1 回書いた。失敗は無い | `msix-package-build-phase-c.ps1` |
| 本物の `%LOCALAPPDATA%\areka` を走りの前後で比べる | msix-package-build | 使い捨てで書き、2 回使った。Claude の Bash からは見え方が違った | `msix-package-build-lib.ps1` |
| 管理者の窓で開発者が 1 回だけ打ち、机の番を待って始まるスクリプトの型 | msix-package-build | 管理者でないと動かない検査と、机の番を合わせる手段が無い。通しの動作は未確認 | `msix-package-build-wack-run.ps1` |

ぱすた開発は、マウスの操作の後に台詞が残っているかを `dump_balloon` で取る所までの一式を望んでいる。areka v0.4.0 の後の確かめで使う。

## B. 実装とレビューの確かめの道具

| 道具 | 望んだセッション | 困った事実 |
|---|---|---|
| 本番のコードを 1 か所壊し、テストが赤になるのを見て、元のバイト列へ戻す | audit-app-leftovers | 4 タスクで 12 回、手で壊して手で戻した。戻し忘れは無い |
| もともと在る `bindings.rs` の分を除き、新しい警告だけを出す `cargo check` | audit-app-leftovers | 毎回、絞り込みを書いている。末尾の 15 行しか見なかったレビューが 1 回在った |
| 全体テストで赤になったテストだけを、同じ実行ファイルで回し直す | crate-tangle-survey | `cargo test -p` では建て直しになり、実行ファイルを探すシェルを 2 回書いた |

## C. ロードマップの道具（置き場の候補は `.claude/skills/kiro-next/scripts/`）

| 道具 | 望んだセッション | 困った事実 |
|---|---|---|
| spec の実数と、`roadmap.md`・`focus.md` に書いた本数の突き合わせと数え直し | crate-tangle-survey・areka棚卸 | 完了のたびに 2 つのファイルの 7 か所を手で直す。57 と書いた数が、実際は 56 だった。台帳とフォルダの突き合わせは、使い方の説明によれば `scan.py` に在る。残りの数をどこまで見るかは確かめていない |
| `roadmap.md` の表の行を、名前で指して書き換え・移動・削除する | areka棚卸 | 使い捨てを 2 本書いた。同じ名前が 2 つの表に在り、1 回失敗した |
| spec どうし、またはブランチと、触るファイルの重なりを出す | areka棚卸 | 使い捨てを 2 回書いた。2 回目は、同じ名前の別ファイルまで当たった。実物の写しは `roadmap-tools/foot.sample.py` |

## D. ゴーストの公開と送り先の確かめ（使うのは主に ghost_dev のリポジトリ）

| 道具 | 望んだセッション | 困った事実 |
|---|---|---|
| MCP で送る前に、相手が SSP か areka かを確かめ、違えば止める | emo2開発・ぱすた開発 | 2026-11-01 に、SSP へ送ったつもりの台本が areka に届いた。以後は毎回、手で確かめている |
| GitHub Pages の配信を待ち、公開した NAR を取り寄せて照合する | emo2開発・ぱすた開発 | リリースのたびに手でつないでいる。ぱすた開発によれば、12 月だけで 5 回以上 |
| 配布物の NAR・ハッシュ・`updates.txt` が合うかを 1 行で返す | emo2開発（いちばん欲しい物） | 4 回作り直した。1 回は基点を間違え、99 件を誤って不合格と出した |

## E. ほか

- コネクタの大きな出力から、メールの本文だけを取り出す（areka MSIX化・ストア公開・リリース自動化）。その場で 2 回書いた。優先度は低いと、本人が書いている。
