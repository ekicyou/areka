# 設計の検証: balloon-markers

- 検証日: 2026-12-23
- 対象: `design.md`（コミット `c7bb0bb`）・`requirements.md`（承認済み）・`research.md`
- 基準: `.claude/skills/kiro-validate-design/rules/design-review.md`（分析 → 重大な問題 → 良い点 → GO/NO-GO）
- 照合したコード: 作業ブランチの `crates/`。読んだだけで、ビルド・テスト・SSP での測りはしていない（クラウドの Linux）

## 設計の検証のまとめ

設計は今の作りに合っている。依存の向き・トークの始まりの順・フレームの相の順・ファイルの行数の主張は、照合した範囲でコードと一致した。要件にも部品と口が対応している。重大な問題は 3 件ある。更新の途中のゴーストの切り替え・描画装置の作り直し・`dump_balloon` の待ちで、どれも正常な流れの外で起きる。骨組みを変えずに直せるので、判定は **GO（タスク分解の前に 3 件を design.md へ反映する条件つき）** とする。

### コードとの照合

| 主張 | 結果 | 根拠 |
| ---- | ---- | ---- |
| `begin_talk` はトークごとに 1 回、最初の合図より前。前のトークは合流済み | ○ | `crates/areka-ghost/src/dispatcher.rs:436-466` |
| 時刻の無い `TalkBegan` も合図と同じ列で順を守る | ○ | `crates/areka-emo-text/src/actor_held.rs` の `hold`。列が空ならその場で当たり、空でなければ後ろに並ぶ |
| 文字の受け口を包むのは `ScopeGate::new(text)` の 1 か所 | ○ | `crates/areka-session/src/runtime_boot.rs:94` |
| 先読みの空回しでタグが先に効かない | ○ | 空回しは `TextLayerState` だけに当たる。`TextLayerRuntime::apply_cue`（`actor.rs:451`）は時刻の来た合図だけを受ける |
| 数の受け渡し → 開閉の判断 → 拡大率 → 文字の順が 1 フレームに収まる | ○ | `crates/areka-runtime/src/frame.rs:232`・`:286`・`:340`。開いた本体側は同じフレームで印を描ける |
| `delivered()` が次の tick を起こす | ○ | `crates/areka/src/tick_gate_config.rs:61-67`。`areka-kanade` は `areka-actor` に依存済み |
| `TalkMeta` に欄を足しても、組み立てる側は壊れない | ○ | `crates/` の組み立ては全部 `default()` か `..Default::default()` |
| 欄を足す `Waiting` を組む所は、変えるファイルの表に全部在る | **×** | 表に無い 2 か所がある（軽い問題 1） |
| 族の表で要件 2.1・2.2 の順になる | ○ | `crates/areka-emo-present/src/balloon.rs` の `prefix_chain` |
| 変えるファイルの行数・純粋なソースの数 122 | ○ | 表のうち `crates/areka-parsers`・`areka-emo-*`・`areka-runtime`・`areka/src/{update,mcp}` の主なファイルを `wc -l` で照合し、全部一致 |

## 重大な問題

🔴 **重大な問題 1**: 更新の途中でゴーストが替わると、次のゴーストのバルーンに前のゴーストの進み具合が出る

**懸念**: `FileStarted` は `order_seat` の席の文字の層へ渡る。ところが、更新中に断られるのはメニューからの切り替えだけで（`crates/areka-session/src/ghost_switch_entry.rs:145`）、台本の `\![change,ghost,…]` は `ChangeOrigin::Automatic` で受け付けられる（同 `:52-66`）。席の番号は変わらず、文字の層だけが新しくなる。更新のスレッドは、ゴーストが居なくなってもイベントを捨てるだけで、エンジンを回し続ける（`crates/areka/src/update/procedure.rs:261-274`）。設計は「新しい層に渡った `None`」だけを扱い、`Some` を扱っていない。
**影響**: 切り替えた後の別のゴーストに、依頼が終わるまでファイル名と数が出る。そのゴーストの台本が出した `balloonnum` の字も捨てられる。
**提案**: ⑴ 窓口が依頼のゴーストのフォルダ（`UpdateOrder::ghost_dir`・`update/mod.rs:108`）を控え、`FileStarted` を受けたときに席の今の `ghost_dir()` と比べ、違えば `debug!` で捨てる。同じ比べ方は `reload_folder`（`desk.rs:348-371` の `other_ghost`）に在る。⑵ `closed` が真になった後は `file_started` を呼ばない。⑶ `progress_show_tests.rs` に「途中で別のゴーストへ替わったら出さない」を足す。
**追跡**: 要件 7.1・7.3・6.8
**根拠**: design.md「UpdateProgressRoute」の Event Contract

🔴 **重大な問題 2**: 描画装置が作り直された後、出ている印を描き直す決まりが無い

**懸念**: 矢印と文字の面は、`GraphicsCore` の変化を見て全部捨て、作り直す（`crates/areka-emo-text/src/actor_present.rs:180-210` の `drop_renders_after_device_change`）。状態の印の面はこの一覧（`runtime.surfaces`）に入らない。設計が装置の変化で捨てるのは `StatusPainter` と失敗の覚えだけである。`StatusSurface` は寸法と項目が同じなら描かないので、古い装置で作った節が残る。変化の印 `seen_graphics` も、先に走る `present_frame` が控えてしまい、後の段からは見えない。
**影響**: 進み具合の字・SSTP の印・静止画のオンラインの印は、中身が変わるまで古い装置の節のままになる。装置の作り直しの後に印が消えたままになるか、描画に失敗するおそれがある。
**提案**: ⑴ `StatusSurface` も装置の変化で全部片付け、同じフレームで作り直すと決める。時計の始まりは捨てない。⑵ `present_status_marks` は、変化の時刻を自分の欄に控える。⑶ `StatusPainter::new` は `with_graphics_core`（同 `:215`）を通す。`resource_scope` を直に使うと、道具を作っただけで変化の印が立ち、捨てて作り直すことをくり返す（同 `:212-214`）。⑷ `actor_status_present_tests.rs` に、装置の変化の後に描き直すテストを足す。
**追跡**: 要件 3.1・6.8・8.2・10.1
**根拠**: design.md「StatusSurface・StatusLine」「ActorStatus」、Error Handling の表

🔴 **重大な問題 3**: 描く中身の無い印の面が在ると、`dump_balloon` が答えを返さない

**懸念**: 節の無い面には描画面が作られず、読み戻しは `Ok(None)` のままになる。今の矢印は「子が無ければ重ねない」と先に除いている（`crates/areka/src/mcp/dump_balloon.rs:102-109`）。設計の `layers_of` は「合成されていない面が在れば `Ok(None)`」とだけ書き、この除きが無い。中身の無い面は設計の中で生まれる。`bake_status_line` は切られて何も残らなければ `None` を返し（例: `sstpmessage.xr` が `x` より左）、上限を越えた寸も描かない。`later` には期限が無く、待つ間は毎フレーム tick を起こす（`crates/areka/src/mcp/mod.rs:152-196`）。
**影響**: そのバルーンの `dump_balloon` は、呼び出し側があきらめるまで終わらない。その間は tick も止まらない。
**提案**: ⑴ `StatusSurface` に「描いた節が在るか」の読み口を足し、`layers_of` は節の無い面を飛ばす。⑵ `Ok(None)` で待つのは、節が在ってまだ合成していない面だけにする。⑶ `dump_balloon_layers_tests.rs` に、切られて何も残らない字のバルーンで答えが返るテストを足す。
**追跡**: 要件 10.8〜10.11
**根拠**: design.md「DumpLayers」、「StatusSurface・StatusLine」の `bake_status_line`

## 良い点

- **判断を値だけの関数に分けている**: 置き場・時計・状態・出す物の選びの 4 ファイルは World も COM も触らない。SSP の測りが仮の答えと違っても、直す所が「測って決める値」の表で 1 か所ずつに決まる。
- **本体側の開閉が、今の判断の作りに沿っている**: `\c` の隠しの取り消しを `decide_content` と `decide_timeout` の間に置くので、時間切れの計測は開いた本体側を見えている物として数える。最後の段は、このフレームの発行を重ねた姿で決めるので、時間切れと中断の後に開き直さない。表示が実らないときも、`roll_back_show` の巻き戻しと `online_opened` で毎フレームの試し直しを避けられる。

## 最終の判定

**判定**: **GO（条件つき）**

**理由**: 骨組みと依存の向きに、今のコードとの食い違いは無い。重大な 3 件は、決まりを数行足せば直る。直さずにタスクへ進むと、テストの項目から漏れて実機でも見つけにくい。

**次の手順**: 設計の討議で 3 件と下の軽い問題を design.md に反映し、`/kiro-spec-tasks balloon-markers` へ進む。設計の作り直しと再検証は要らない。

## 軽い問題

| # | 場所 | 問題 | 直し方 |
| ---- | ---- | ---- | ---- |
| 1 | Modified Files・KanadeSstpAsk | `Waiting` は `schedule/host_complete.rs:103` と `schedule/other_ghost.rs:97` でも全部の欄を書いて組む。欄を足すとビルドが通らない | 2 ファイルを表に足し、`show: None` と書く。テストの組み立ても同じに直す |
| 2 | OnlineBodyDecision | 「ほかの箱に字が出ている」は、直前の提示の写し（`shown_boxes`）で読む。可視性の相は提示より前なので、箱が出た・消えたことは次の tick まで分からず、その tick を起こす物が無い | `forced` の間に提示の後の写しが変わったら、`TickWaker::wake` を 1 回呼ぶと書く |
| 3 | Modified Files の `actor_forget.rs` の行 | 忘れるときに状態の印の面をどうするかが無い。親の窓が先に消えていることもある | 面も片付けると書き、持ち主が既に居ない場合は警告を出さない |
| 4 | OnlineBodyDecision・Monitoring | `issue_show` の記録は契機が `content` に固定されている（`balloon_visibility_phase.rs:749-778`）。`online_mode` で開くのに失敗しても `content` と出る | `Show` に契機を持たせるか、失敗の記録の契機は `content` のままと書く。同ファイルは 973 行なので、足す行数も見積もる |
| 5 | PictureLoad | `animated::load` には `premultiplied` の引数も在り、設計に値が無い。警告の文も「bake: …」で始まる | `true`（矢印の `decode` と同じ）を渡すと書く。文はそのまま使うと決めるか、印の読みと分かる語を鍵に入れる |
| 6 | StatusState の `message_of` | `visible` が偽でマーカーの文字列が渡された台詞では、タグの字が出る。要件 9.4 は「渡されている間はタグの字を出さない」と書き、`nodescript` のときを決めていない | どちらにするかを仮定の一覧に足す |
| 7 | StatusPlan・Open Questions | 隠れたバルーンが同じ SSTP の台詞の間にまた出たら印も出す、という読み（要件 8.7）が、仮定の一覧に無い | 仮定の一覧に足す |
| 8 | DumpLayers | 隠れたバルーンを撮ると、今は最後の字が写る。設計では面を片付けるので、状態の印は写らない | 要件 10.8 の「出ている」どおりと 1 行書き、差の文書にも載せる |
