# 試験の手引き

areka の試験の書き方と回し方の手引き。

## 実機の試験

本物の areka を子のプロセスとして立て、MCP のツールを呼び、閉じて確かめる試験は、窓口のクレート `real-run-kit`（`crates/real-run-kit/`）を使って書く。子の起こし方・空いた番号の選び方・32bit の仲介の揃え方・MCP の呼び出し・閉じ方・落ちた回の証拠は窓口が持つので、試験の側には書かない。窓口は `[dev-dependencies]` からだけ引く（`[dependencies]` へ置くと `log-capture-kit/tests/sample_path_guard_test.rs` が赤にする）。

```toml
[dev-dependencies]
real-run-kit = { path = "../real-run-kit" }
```

流れは「立てる → 呼ぶ → 閉じる」の 3 つ。例はクレートの説明（`crates/real-run-kit/src/lib.rs`）にもある。

```rust
use real_run_kit::{EndedBy, Launch, RealRun};

let mut run = RealRun::new(env!("CARGO_BIN_EXE_areka"))
    .launch(Launch::Sample { name: "emo2".into(), balloon: Some("emo2-kakukaku".into()) })
    .spawn();
let reply = run
    .call_until("get_log", r#"{"log_type":"status"}"#, "本物のゴースト窓を開きました")
    .unwrap_or_else(|e| panic!("get_log を呼べませんでした: {e}\n{}", run.output()));
assert!(!reply.is_error, "{}", reply.text);
let ended = run.close();
assert_eq!(ended.by, EndedBy::UserClose, "{}", run.output());
```

### 立て方

`RealRun::new(env!("CARGO_BIN_EXE_areka"))` に、起動するものを `.launch(..)` で 1 つ選び、`.spawn()` で子を起こす。立て方は次の 4 通り。

| 指定 | 起動するもの |
|---|---|
| `Launch::Sample { name, balloon }` | 検体のゴースト（`sample-ghost-kit` の名前）。その回だけの写しを取り、ゴーストのフォルダ（と同梱バルーンのフォルダ）を位置の引数で渡す |
| `Launch::SampleRoot { name }` | 検体の写しの根を根として渡す（どのゴーストを起こすかは areka が根から決める） |
| `Launch::Root(path)` | 任意の根を根として渡す |
| `Launch::Empty`（既定） | その回だけの空の根 |

どの立て方でも、子には回の置き場の根・記憶の置き場（`<回>\profile`）・空いた MCP の番号・`RUST_LOG=info`・保険の自動終了（45 秒）を渡す。開発者の本物の根や記憶の置き場は受け継がない。既定は次で上書きできる。

- `.profile_dir(path)`（記憶の置き場）・`.mcp_port(n)`（MCP の番号）・`.rust_log(filter)`（記録の段）・`.safety_exit(d)`（保険の自動終了）・`.deadline(d)`（どの待ちにも使う締切・既定 60 秒）
- `.env(名, 値)`（任意の環境変数。窓口の既定より後に置くので何でも上書きできる。`AREKA_MCP_PORT` を積んだときは最後の値が子の待ち受ける番号で、窓口もその番号へ話しかけ `run.mcp_port()` もそれを返す。番号として読めなければ `spawn` が panic する＝番号は `.mcp_port(n)` で渡すのが本筋）・`.arg(引数)`（位置の引数の後ろに足す）
- `.before_spawn(|staged| ..)`（起こす直前に 1 度だけ呼ぶ。写しの書き換えや、`staged.ensure_i686(..)` で試験用の 32bit の DLL を揃える）

`.rust_log(..)` で窓口が頼る行の出所（`areka_mcp::server`・`areka_session::app_exit`）が info より絞られるときは、窓口が `,<出所>=info` を足す。名指しの判定は `EnvFilter` と同じ素の前方一致なので、`areka=debug` はそのまま、`areka_mcp=debug` には `,areka_session::app_exit=info` が足される。

### ツールの呼び方と失敗の見分け

- `run.call(ツール, 引数の JSON)` は 1 回だけ呼ぶ。引数は JSON の object の文（`"{}"` でよい）。
- `run.call_until(ツール, 引数の JSON, 文字列)` は、答えの文にその文字列が現れるまで呼び直す。締切までに現れなければ、最後の答えを添えて panic する。
- `run.wait_for(文字列)` は、子の出力（標準出力と標準エラー）にその文字列が現れるまで待つ。

答えは `Ok(ToolReply)` で、`text` が答えの文、`is_error` が真ならツールが失敗を答えた（成功の答えと見分ける）。呼べなかったときは `Err(McpError)` で、訳は 4 つに分かれる。

| 訳 | 意味 |
|---|---|
| `McpError::ListenFailed { port, line }` | 子の記録が待受を始められなかったことを示した（`line` はその行） |
| `McpError::Unreachable { target, reason }` | つながらない・答えが読めない・締切を過ぎた |
| `McpError::ChildExited(exited)` | 呼び出しの前か途中で子が終わった（`exited.status` が終わり方） |
| `McpError::Refused { code, message }` | 相手が JSON-RPC の誤りを答えた（引数が道具の形に合わない・知らない道具など。つなぎはそのまま使える） |

赤の文には `run.output()`（標準出力と標準エラーの全文）を添えると、読むときに置き場を開かずに済む。

### 閉じ方と、自分で終わるのを待つ形

- `run.close()` は利用者と同じ閉じ方（閉じる知らせ）で閉じる。答えを得たら保険の自動終了を待たずにこれで閉じる。
- `run.wait_exit()` は閉じる知らせを送らず、子が自分で終わるのを待つ。保険の自動終了や、ゴーストの台本からの終了を確かめる試験で使う。

どちらも締切までに終わらなければ、子を止めて回収してから panic する。返す `Ended` の `status` が終了コード、`by` が終わり方（`EndedBy::UserClose`＝利用者と同じ閉じ方・`SafetyExit`＝保険の自動終了・`Other(..)`＝ほかの出所・`Unlogged`＝終わり方の行が無い）。2 度目からは同じ答えを返す。どちらも呼ばずに取っ手を捨てると、窓口が閉じる知らせで閉じる。締切までに終わらず子を止めたときは、理由を書いて panic する（閉じ忘れて子を止めた回は赤になり、証拠が残る）。既に別の失敗で panic している途中なら panic を重ねず、標準エラーに `real-run-kit: stopped child <番号> that did not close within <締切> (dropped while panicking)` の 1 行を出す。

### 残した証拠の場所と読み方

回の置き場は `target\test-roots\areka-rr-<プロセスの番号>-<連番>\` に作る。成功した回は消え、落ちた回だけが残り、標準エラーに `real-run-kit: kept failed run: <場所>` の 1 行が出る（ASCII でない字は `\u{XXXX}` の形で出る）。中身は次のとおり。

| 名前 | 中身 |
|---|---|
| `stdout.log` | 子の標準出力の全文 |
| `stderr.log` | 子の標準エラーの全文 |
| `sample\` | 検体の写し（検体で立てた回だけ）。子が書き換えた後の姿 |
| `root\`・`profile\` | 子へ渡した根と記憶の置き場 |
| `.copy-work\` | 写しを複写した作業の空の棚。気にしなくてよい |

残った置き場は自動では消えない。読み終えたら自分で消す。

### 試験は panic で落とす

落ちたかどうかは、取っ手を捨てるときに panic の途中かどうかで決める。試験は `assert!`・`panic!`・`unwrap` で落とし、`Result` を返す形（`fn t() -> Result<..>`）で書かない。`Err` を返して落ちた試験は panic を通らないので、証拠が残らない。

### 32bit の仲介の建て方

SHIORI を読むゴーストには、`areka.exe` の隣の仲介 `areka-shiori-host.<arch>.exe` が要る。`<arch>` は x86（32bit）・x64・arm64 の 3 つで、32bit の SHIORI は x86 の物が読む。窓口（`real-run-kit`）は立てるたびに `areka.exe` の隣へ 32bit の `areka-shiori-host.x86.exe` を揃える（環境変数 `AREKA_SHIORI_HOST_EXE` → `target\i686-pc-windows-msvc\debug` → `release` の順に、32bit の `areka-shiori-host.exe` を元として探す）。隣が 32bit でも、元と長さか更新時刻が違えば写し直す（組み直した仲介が古い写しに隠れない）。環境変数は必ず確かめ、指す物が無いか 32bit でなければ、隣が 32bit でも panic する。元がどこにも無く隣が 32bit ならそれを使う。隣も無ければ、探した場所と建て方を添えて panic するので、先に建てておく。開発の机では、明示のターゲットで建てた `target\<ターゲット>\debug\areka-shiori-host.exe` を `tools/sync-helpers.ps1` が `target\debug\areka-shiori-host.<arch>.exe` へ写す（全体テストの最後の段 `helpers beside areka.exe` が呼ぶ）。x86 と今の機械の arch は必ず要り、ほかは建ててあれば置く。cargo の出力（接尾辞なし）には触れない。写すのは置き先が無い・大きさか更新の時刻が写し元と違うときだけで、置いた物は機械の種類が名前の arch と合うかを確かめる。

```powershell
cargo build -p areka-shiori-host --target i686-pc-windows-msvc
pwsh -NoProfile -File tools/sync-helpers.ps1
```

### 負荷の走りと同じ時間に回さない

実機の試験は本物の窓を出し、CPU と GPU を使う。負荷の走り（`areka-test-binary-stability` の走行）と同じ時間に回すと、両方の結果が乱れるので重ねない。実機の試験を 1 本ずつ回す机のことは、机の貸し出しの手順書 `doc/impl-watch.md` を見る。

### 通知領域の土台の実機の確かめ

本物の Windows App Runtime の上で土台を起こす試験は `crates/areka/tests/reactor_real_run.rs`。環境変数 `AREKA_REACTOR_REAL_RUN=1` を置いたときだけ子を起こし、置かないときは素通りする（常時の `cargo test -p areka` では回らない）。回す前に排他テストの机を借りる（`doc/impl-watch.md`）。子の根・記憶の置き場・一時の置き場は、すべてそのワークツリーの `target\` の下に置く。

```powershell
$env:AREKA_REACTOR_REAL_RUN="1"; cargo test -p areka --test reactor_real_run -- present_ absent_cycle --test-threads=1 --nocapture
```

- 入力を送る走りなので、帯を付けて回す。呼び方は「[マウスかキーボードを奪う走りに帯を付ける](#マウスかキーボードを奪う走りに帯を付ける)」を見る
- 上のコマンドは 10 本を回し、343 秒かかった（2026-12-23 の実測。建てる時間は入らない）。1 本ずつ回し（`--test-threads=1`）、ほかの実機の試験や負荷の走りと重ねない
- `present_ absent_cycle` を外すと、`probe`（メニューの振る舞いの測り・9 本）と `tray`（通知領域のアイコン・5 本）も回る。`probe` だけで 689 秒かかったことがある。利用者の机に次のことをするので、要るときだけ名前で選んで回す
  - `probe_theme_` は、Windows の「既定のアプリ モード」（`AppsUseLightTheme`）を暗い・明るいに切り替え、終わりに元の値へ戻す。ほかのアプリの色も一時的に替わる。途中でプロセスを強制終了すると戻らない
  - Windows キー・Alt+Tab・Win+B などのキーとマウスを送り、隠れているインジケーターも開く
  - `tray` は、先に i686 の仲介を建てておく（`cargo build -p areka-shiori-host --target i686-pc-windows-msvc`）
- エクスプローラーを止める `icons_come_back_after_an_explorer_restart` と、拡大率を人が替える `icons_follow_a_scale_change_and_its_restore` は `#[ignore]`。名前を絞らなくても、`--ignored` を付けない限り回らない。開発者の承諾を得て、1 本ずつ名前で選んで回す
- 台本の `\![set,tasktrayicon,…]` で通知領域のアイコンを差し替える走りは 3 本ある。どれも `#[ignore]` で、排他テストの机を借り、帯を付けて 1 本ずつ回す。答えは `target\reactor-tray\` に残る（`script.txt`・`script-restart.txt`・`script-scale.txt`）。`not_met` か `unmeasured` の答えが 1 つでもあれば落ちる。先に次の 2 つを建てる

  ```powershell
  cargo build --locked -p areka-shiori-host --target i686-pc-windows-msvc
  cargo test --locked -p areka --test reactor_real_run --no-run
  ```

  - 差し替え・戻し・断り・ゴーストの切り替えを見る走り。約 3 分で、マウスでアイコンを押す

    ```powershell
    $env:AREKA_REACTOR_REAL_RUN="1"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test --locked -p areka --test reactor_real_run gui_a_script_replaces -- --ignored --test-threads=1 --nocapture
    ```

  - 残りの 2 本は利用者の机に触るので、開発者の承諾を得てから回す。環境変数 `AREKA_TRAY_RETURN_RUN` が無ければ、何もせずに通る
  - エクスプローラーの立ち上げ直しの後も差し替えが残ることを見る走り。エクスプローラーを 1 回止めて戻す。途中で落ちたときも、エクスプローラーが動いていなければ起こす

    ```powershell
    $env:AREKA_REACTOR_REAL_RUN="1"; $env:AREKA_TRAY_RETURN_RUN="1"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test --locked -p areka --test reactor_real_run gui_a_replaced_tray_icon_returns -- --ignored --test-threads=1 --nocapture
    ```

  - 拡大率の変化の後も差し替えが残ることと、差し替えたファイルを消した後は標準のアイコンと警告になることを見る走り。エクスプローラーは止めない

    ```powershell
    $env:AREKA_REACTOR_REAL_RUN="1"; $env:AREKA_TRAY_RETURN_RUN="1"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test --locked -p areka --test reactor_real_run gui_a_replaced_tray_icon_follows -- --ignored --test-threads=1 --nocapture
    ```

    - 走りは拡大率を替えない。標準エラーに `[script-scale] # waiting for scale change` で始まる行が出たら、人が Windows の設定で主モニターの拡大率を替える。`[script-scale] # waiting for scale restore` で始まる行が出たら、元へ戻す。どちらも 4 分まで待つ。替えた後は、マウスとキーボードに触らない
    - 終わるときに拡大率が元に戻っていなければ、`[script-scale] RESTORE THE DISPLAY SCALE` で始まる行を出し、人が戻すのを 4 分まで待つ
  - 2 本とも、プロセスを強制終了すると、エクスプローラーを起こすことも拡大率が戻るのを待つことも行われない
- 使える（ロックされていない）デスクトップと、前面の窓が要る。`pick` は出た部品の矩形の中を `SendInput` で押すので、画面が使えない時刻（席を外した後など）は、子を立てる前に前面の窓が無いことで止まる
- 子は、ふだんは Windows App Runtime が「無い」ものとして立つ。本物の土台を起こすのは、この試験の「在る」側の走り（`present_` で始まる 9 本）だけ。「無い」側の走り（`absent_cycle`）は既定のまま立てて、使えないことの記録と終了コード 0 を確かめる
- 筋書き `info`（`present_info_` で始まる 2 本）は、バージョン情報の窓を開いて前へ出し、窓の閉鎖要求では窓だけが消えて areka と土台が残ること、areka の終了では窓も一緒に閉じることを確かめる
- 筋書き `readme`（`present_readme_` で始まる 2 本）は、説明書の窓の閉鎖要求では説明書の窓だけが消えること、約 1 MB の説明書を開いても演者の描画が続くことを確かめる
- 筋書き `settings`（`present_settings_` で始まる 2 本）は、設定の窓を開いて前へ出し、窓の閉鎖要求では窓だけが消えて areka と土台が残ること、窓を開いたまま areka を終えても終了コード 0 でプロセスが残らないことを確かめる
- ツールチップの測り（`gui_tooltip_` で始まる 11 本・`#[ignore]`）のうち 4 本は、筋書き `tooltip`・`tooltip-cycle` で、カーソルとの往復・前面の窓・1 回目の押下・大きさと場所を測り、答えを `target\reactor-tooltip\` に残す。`-- --ignored gui_tooltip_ --test-threads=1 --nocapture` を付けると、次の 2 項の 7 本も一緒に回る。この 4 本だけを回すときは、`gui_tooltip_` の代わりに `gui_tooltip_texts_ gui_tooltip_cycle_ gui_tooltip_first_` を書く。所要は `crates/areka/tests/reactor_real_run/tooltip.rs` の頭に書いてある
- 別の 3 本（`gui_tooltip_hover_` で始まる）は、筋書きを使わず、当たり判定の上でカーソルを止めて本物のツールチップを出す。画面ごとの場所と大きさ・カーソルの絵との重なり・キャラクターやメニューとの順・土台の無い起動を測り、答えを `target\reactor-tooltip-hover\` に残す。`-- --ignored gui_tooltip_hover_ --test-threads=1 --nocapture` を付けて回す。画面の並び・拡大率・カーソルの大きさは読むだけで変えない。替えた設定で測るときは、設定を替えてから `gui_tooltip_hover_on_every_screen` の 1 本を回す。測れる点と測れない点は、`screens.txt` の始めの `can_measure` の行に出る
- 残りの 4 本（`gui_tooltip_link_hover_` で始まる）は、バルーンとシェルの箱のリンクの上でカーソルを止め、行き先かゴーストの答えのツールチップを出す。出し入れ・場所・長い URL の折り返し・`\v` の後の重なり・`\b[-1]` でバルーンが隠れたときに消えること・1 回目の左クリック・前面の窓を測り、答えを `target\reactor-link-hover\` に残す。`-- --ignored gui_tooltip_link_hover_ --test-threads=1 --nocapture` を付けて回す。1 本は約 1 分で、`not_met` の答えがあれば、その行を全部書いて落ちる。測れる点と測れない点は、各記録の始めの `can_measure` の行に出る。`gui_tooltip_link_hover_above_the_primary_screen` は、y が負の画面が無ければ「測れない」（`unmeasured`）と残して通る
- 1 本だけ回すときは名前を足す（例: `present_pick`）

### 上限いっぱいの説明書の実機の確かめ

`crates/areka/tests/readme_markdown_real_run.rs` は、検体 `emo2` の写しのゴースト・シェル・バルーンに上限いっぱいの `readme.md` と画像を置き、説明書の窓を開く。`AREKA_REACTOR_REAL_RUN` を置いたときだけ子を起こし、置かないときは素通りする。本物の窓を出すので、排他テストの机を借りて回す（`doc/impl-watch.md`）。マウスとキーの入力は送らないが、窓が開発者の入力を奪いうるので、帯も付ける（「[マウスかキーボードを奪う走りに帯を付ける](#マウスかキーボードを奪う走りに帯を付ける)」）。応えない時間の上限は最適化したビルドの実測から決めたので、必ず `--release` を付ける。

```powershell
$env:AREKA_REACTOR_REAL_RUN="1"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test --release -p areka --test readme_markdown_real_run three_readmes -- --nocapture
```

- 置く場所を回して 3 回起こし、いちばん長く応えなかった置き方をもう 2 回起こす
- 確かめること: 落ちずに開くこと、切った・断った・失敗の記録が無いこと、描画の tick が途切れないこと、終了コード 0、開いた窓が応えない時間が 5 秒以内であること
- 開くまでの時間などの記録と画面の写しは `target\readme-markdown\` に残る

### 窓の開閉をくり返すメモリの測り

`crates/areka/tests/window_reopen_real_run.rs` は、窓の開閉をくり返し、1 回あたりの private とハンドルの増えを出す。`AREKA_WINDOW_REOPEN` に開閉の回数を置いたときだけ子を起こし、置かないときは素通りする。どの走りも画面に窓を出すので、帯を付けて回す（「[マウスかキーボードを奪う走りに帯を付ける](#マウスかキーボードを奪う走りに帯を付ける)」）。排他テストの机は、待つだけの走り（`*_idle`）のほかで借りる（`doc/impl-watch.md`）。必ず `--release` を付ける。

```powershell
cargo build --release -p areka-reactor --examples
cargo test --release -p areka --test window_reopen_real_run --no-run
$env:AREKA_WINDOW_REOPEN="100"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test --release -p areka --test window_reopen_real_run upstream_idle -- --exact --nocapture
$env:AREKA_WINDOW_REOPEN="100"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test --release -p areka --test window_reopen_real_run upstream_text -- --exact --nocapture
```

- 走りは名前を 1 つ指して回す（名前の頭は、相手が `areka_`・`foundation_`・`upstream_`）。先に、同じ組の `*_idle` を同じ回数で回す
- 100 回で 1 本約 9 分。100 回より少ない走りは目安で、増えの有無を決めない
- `close_races`・`close_ways`・`reopen_fresh` は増えを測らず、窓の動きを確かめる。後の 2 本は本物のマウスとキーを使う
- 結果は `target\window-reopen\<走りの名>.txt` に残る。`windows-reactor` か Windows App Runtime の版を上げるときに回す 3 本と、比べる値は `.kiro/steering/tech.md` に在る

### MAKOTO の DLL の実機の確かめ

`crates/areka/tests/makoto_real_run.rs` は、MAKOTO の DLL を置いた検体 `emo2` の写しを本物の areka で起こし、MCP の `sakurascript` で台詞を 2 つ流す。再生へ渡った台本を `get_log` の `script` で読み、DLL が足した語と順を判定する。本物の窓を出すので `#[ignore]` を付けてあり、環境変数を置かなければ、`--ignored` を付けても素通りする。排他テストの机を借り（`doc/impl-watch.md`）、帯を付けて回す。

```powershell
cargo build --locked --target i686-pc-windows-msvc -p areka-shiori-host -p areka-shiori-makoto-testdll
cargo test --locked -p areka --test makoto_real_run --no-run
$env:AREKA_MAKOTO_REAL_RUN="1"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test --locked -p areka --test makoto_real_run -- --ignored gui_ --test-threads=1 --nocapture
```

| 環境変数 | 走り |
|---|---|
| `AREKA_MAKOTO_REAL_RUN`（空でない値） | 試験用の DLL で 4 回起こす。Shift_JIS の応答が化けないことと、ゴースト側・シェル側・両方の 3 通りを確かめる |
| `AREKA_MAKOTO_REAL_RUN_DIRS`（`<ゴースト側に置くフォルダ>;<シェル側に置くフォルダ>`） | 渡したフォルダの中身を写しに置き、3 通りで 3 回起こす |

- フォルダの中身は、ゴースト側では `ghost\master`、シェル側では `shell\master` の直下へ写される。検体に同じ名前のファイルが在れば写さず、`not copied (exists)` の行に出す
- 使う DLL は、フォルダの直下の `makoto.dll` か、1 つだけ在る DLL。名前が `makoto.dll` でなければ、写しの `descript.txt` に `makoto,<名前>` を足す
- 2 つのフォルダの辞書は、台詞の末尾に別々の語を足すものにする。語が同じだと順を見分けられず、赤になる
- 再生へ渡った台本・MAKOTO の記録の行・時間は `target\makoto-real-run\` に残る


### 二重起動の引き渡しの実機の確かめ

`crates/areka/tests/boot_handoff_real_run.rs` は、本物の areka を同じ記憶の置き場で 2 つ起こす。最大化した試験の窓で 1 つ目のゴーストの窓を隠してから、`--ghost` を付けて 2 つ目を起こし、次の 3 つを確かめる: 2 つ目が窓を出さずに終了コード 0 で終わること、1 つ目の窓が試験の窓より手前に出ること、MCP のゴーストの一覧に 2 体目が並ぶこと。`AREKA_BOOT_HANDOFF_REAL_RUN` を置いたときだけ子を起こし、置かないときは素通りする（全体テストの段 `gui tests` でも素通りする）。窓を出し、マウスで 1 回クリックするので、排他テストの机を借り（`doc/impl-watch.md`）、帯を付けて回す（「[マウスかキーボードを奪う走りに帯を付ける](#マウスかキーボードを奪う走りに帯を付ける)」）。

```powershell
cargo test -p areka --test boot_handoff_real_run --no-run
$env:AREKA_BOOT_HANDOFF_REAL_RUN="1"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test -p areka --test boot_handoff_real_run -- --ignored --exact gui_second_areka_hands_over_and_first_comes_to_front --test-threads=1 --nocapture
```

### emo2 の実機の試験とくり返し

emo2 の検体を本物の areka で起こす試験は 2 本ある。どちらも環境変数で明示したときだけ子を起こし、明示しなければ素通りする（常時の `cargo test -p areka` では回らない）。回す前に排他テストの机を借り（`doc/impl-watch.md`）、帯を付けて回す（「[マウスかキーボードを奪う走りに帯を付ける](#マウスかキーボードを奪う走りに帯を付ける)」）。1 本ずつ回し、ほかの実機の試験や負荷の走りと重ねない。回す前に、回す回数と所要時間の見込みを示しておく。

#### 回し方

件 1 の試験（`crates/areka/tests/emo2_real_run.rs`）は、新しい写しから emo2 を 1 回起こし、印（wire 成立・装着・`wrap=BudouxWordWrap`）を待ってから利用者と同じ閉じ方で閉じ、終了コード 0 を確かめる。1 回では揺れを見落とすので、3 回続けて回す。

```powershell
$env:AREKA_EMO2_REAL_RUN="1"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test -p areka --test emo2_real_run -- --nocapture
```

100% 相当で回すときは、子にだけ `__COMPAT_LAYER` を渡す `AREKA_EMO2_COMPAT_LAYER` に互換モードの値を置く（まず `DPIUNAWARE`、効かなければ `GDIDPISCALING DPIUNAWARE`）。時間の 1 行の `primary_dpi=96` で効いたことを見る（200% なら `192`）。

```powershell
$env:AREKA_EMO2_REAL_RUN="1"; $env:AREKA_EMO2_COMPAT_LAYER="DPIUNAWARE"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test -p areka --test emo2_real_run -- --nocapture
```

くり返しの試験（`crates/areka/tests/emo2_first_load_repeat.rs`）は、新しい写しからの最初の起動を `AREKA_EMO2_REPEAT` の回数だけ回し、成功・LOAD の失敗・ほかの失敗を数える。基本の条件は 20 回以上回す。

```powershell
$env:AREKA_EMO2_REPEAT="20"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test -p areka --test emo2_first_load_repeat -- --nocapture
```

LOAD の失敗が 1 回でも出たら、`AREKA_EMO2_REPEAT_DROP` で取り合いの相手を 1 つずつ外した 3 つの条件を、基本と同じ回数ずつ回して失敗の数を比べる。

| `AREKA_EMO2_REPEAT_DROP` | 条件 |
|---|---|
| 無い・空 | 基本。写した直後に起こし、前の回の直後に次を起こし、待つ間に MCP で面とバルーンを読む |
| `gap` | 前の回の終わりから次の起動まで 10 秒あける |
| `copy-wait` | 写しを取った後 10 秒待ってから起こす |
| `no-mcp` | 待つ間の MCP の呼び出しを止める |

```powershell
$env:AREKA_EMO2_REPEAT="20"; $env:AREKA_EMO2_REPEAT_DROP="gap"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test -p areka --test emo2_first_load_repeat -- --nocapture
```

`AREKA_EMO2_REPEAT` が数でない・0 のときと、`AREKA_EMO2_REPEAT_DROP` が上の 3 つ以外のときは、子を起こさずに理由を書いて赤になる。同じ PowerShell で続けて回すときは、前に置いた環境変数が残るので、要らないものは `Remove-Item Env:AREKA_EMO2_REPEAT_DROP` などで消す。

どちらも `-- --nocapture` を付ける。付けないと、次の行が見えない。

```text
emo2_real_run: wire_ms=764 attach_ms=959 wrap_ms=2294 close_ms=19521 talk_to_wrap_ms=72 attach_to_talk_ms=1277 primary_dpi=192
emo2_first_load_repeat run=1/20 outcome=ok: wire_ms=812 attach_ms=1540 ...
emo2_first_load_repeat run=2/20 outcome=load_failed: kept=C:\...\target\test-roots\areka-rr-1234-2
emo2_first_load_repeat: condition=basic runs=20 ok=19 load_failed=1 other_failed=0
```

時間はミリ秒の整数で、見つからない値は `none`。各値の意味は `emo2_real_run.rs` の冒頭の説明にある。

所要時間の見込み（200%・debug 版で測った値）:

- 件 1 の試験: 1 回約 25 秒（22〜26 秒だった）。3 回続けて約 1 分半
- くり返しの基本の条件: 20 回で約 9 分（510 秒だった）。1 回あたり約 25 秒で見積もる
- `gap`・`copy-wait`: 1 回あたり 10 秒ずつ増える（20 回で約 12 分）。`no-mcp` は基本と同じに見込む

#### 落ちた回の証拠と読む順

落ちた回の置き場は消えずに残る（中身は上の「残した証拠の場所と読み方」）。次の順に読む。

1. 置き場を見つける。くり返しなら落ちた回の行の `kept=` に、件 1 の試験なら標準エラーの `real-run-kit: kept failed run: <場所>` の行に場所が出る。くり返しの赤の文の終わりにも、落ちた回の一覧が並ぶ
2. `stdout.log` の `[helper]` の行を読む（補助プロセスの標準エラーを areka が `event="helper_stderr"` の行として記録に書く）。`[helper] SHIORI 初期化の入口: ` の行で仲介が SHIORI のどの入口を呼んだかが分かり、`[helper] LOAD 失敗（ack 0）: ` の行で失敗の訳が分かる。訳が `Legacy(LoadReturnedFalse { last_error: N })` なら、`N` は SHIORI の LOAD が 0 を返した直後に読んだ OS の最後のエラーの値。DLL がこの値を残す約束は無いので、手がかりとしてだけ読む（5＝アクセス拒否・32＝共有違反なら、ファイルの取り合いを疑う。0 なら手がかり無し）
3. `stdout.log` の `event="connect_failed"` の行と、その前後を読む（areka が SHIORI とつなげなかった時刻と、その前に起きていたこと）
4. 写しの中の SHIORI 自身の記録 `sample\ghost\emo2\ghost\master\profile\pasta\logs\` を読む。標準エラーに `real-run-kit: could not copy the failed run's sample: <元> -> <先> (<理由>)` の行が出ていれば、写しは途中までしか残っておらず、この記録の最後が欠けている

#### 件 2（最初の LOAD の失敗）の結論

件 2 は、200% と 100% 相当で合わせて 32 回起こして LOAD の失敗が 0 回だったので、再現しないとして記録した。根拠と各回の値は `.kiro/specs/completed/areka-P0-emo2-real-run-stability/verification.md` にある。次に同じ赤が出たら、上の順で証拠を読み、比べの 3 条件を回す。

## マウスかキーボードを奪う走りに帯を付ける

areka・ゴースト・窓を実際のデスクトップに出す走りは、マウスやキーを送らなくても対象になる（基準は `doc/impl-watch.md` の「判定の基準」）。

走り 1 本は `tools/real-run.ps1` で包む。順番は、作業木の鍵 → 机（`-Desk` のとき）→ 帯 → 20 秒の予告 → マウスとキーボードが 3 秒使われないのを待つ（上限 90 秒）→ コマンドを 1 回 → 帯を消す → 机を返す。同じ作業木の 2 本目は断られる。

| 呼び手 | 呼び方 |
|---|---|
| 主の会話（机を取る） | `pwsh -NoProfile -File tools/real-run.ps1 -Desk "<内容>" -- <コマンド> [引数...]`。番を上限なしで待つのでバックグラウンドで呼ぶ。このセッションの見張り（`watch`）が生きている必要がある。すでに持つ机はそのまま使い、返さない。マージの机を持つ間は断られる |
| サブエージェント（主の会話が机を持つとき） | `-Desk` を省く: `pwsh -NoProfile -File tools/real-run.ps1 -- <コマンド> [引数...]` |

- `pwsh -NoProfile -File` の形で呼ぶ。PowerShell の中から `& ./tools/real-run.ps1 ...` と呼ぶと、90 で断られる。
- `<コマンド>` は実行ファイルにする。スクリプトは `pwsh -NoProfile -File <パス>` の形で渡す。
- 印字される `"<exe>" watch ...`・`"<exe>" return ...` は、Git Bash にはそのまま貼れる。PowerShell では頭に `& ` を付ける。

Rust の実機の試験は、帯が出る時間を短くするために先に建てる。

```powershell
cargo test -p areka --test reactor_real_run --no-run
$env:AREKA_REACTOR_REAL_RUN="1"; pwsh -NoProfile -File tools/real-run.ps1 -Desk "reactor_real_run present" -- cargo test -p areka --test reactor_real_run -- present_ --test-threads=1 --nocapture
```

主の会話が机を持つときは、`-Desk` を省く。

```powershell
$env:AREKA_REACTOR_REAL_RUN="1"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test -p areka --test reactor_real_run -- present_ --test-threads=1 --nocapture
```

### 終了コード

| 終了コード | 場合 | `real-run: ` で始まる行 |
|---|---|---|
| 90 | 走りを始めなかった（引数・コマンド・鍵・机・見張り・帯の問題、またはマウスとキーボードが使われ続けた） | `not started: <理由>`。帯か机の後始末にも失敗したときは、下の `FAIL` の行も出る |
| 91 | 走りは 0 で、途中で帯が消えた・帯を止められなかった・机を返せなかった | `FAIL the banner went away during the run (run exit code <n>)`／`FAIL the banner was not stopped: <理由>`／`FAIL the test desk was not returned: <理由>; run: <返すコマンド>` |
| それ以外 | 走りの終了コード（0 は後始末まで済んだ） | 走りが 0 以外で帯か机にも失敗したときは、上の `FAIL` の行 |

走り自身が 90 か 91 を返すこともある。包みの失敗かどうかは `real-run: ` の行の有無で見分ける。机の番を待つ間は `real-run: waiting for the test desk` が出る。

### 押す相手と途中の点（`tools/mouse-input.ps1`）

```powershell
$targetPid = 0  # 試験の相手のプロセス番号に替える
pwsh -NoProfile -File tools/mouse-input.ps1 -Action click -X 1500 -Y 900 -TargetPid $targetPid
pwsh -NoProfile -File tools/mouse-input.ps1 -Action drag -X -300 -Y 300 -X2 300 -Y2 50 -Via "300,300"
```

- `-TargetPid`（`click`・`rightclick`・`drag`・`cursor -Press`）: 押す位置の窓が相手のプロセスのものでなければ、押さずに終了コード 1。`drag` は始点だけを確かめる。
- `-Via "x,y;x,y"`（`drag`）: 点を順に通る。
- `drag` の道筋が画面の無い所を通るなら、`-Via` の有無によらず、動かさずに終了コード 1。

### 1 つのコマンドに収まらない走り

帯を直接起こす。親にしたプロセスが終わると 2 秒以内に帯が消える。親は試験の相手など、このセッションが開けるプロセスにする（開けなければ `error` の行を出して終了コード 1）。机は別に取る（`doc/impl-watch.md`）。

```powershell
$targetPid = 0  # 試験の相手のプロセス番号に替える
$log = "$PWD\target\real-run-banner.log"; $null = New-Item -ItemType Directory -Force "$PWD\target"
$b = Start-Process pwsh -PassThru -WindowStyle Hidden -RedirectStandardOutput $log -ArgumentList '-NoProfile', '-File', "`"$PWD\tools\real-run-banner.ps1`"", '-ParentId', $targetPid
while (-not (Select-String -Quiet 'banner red' $log)) { if ($b.HasExited) { throw 'the banner did not start' }; Start-Sleep 1 }
```

`banner red` を待ち終えてから操作し、走りが終わったら `Stop-Process -Id $b.Id` で帯を消す。

### 気を付けること

- 帯は画面の写しに写る。試験の相手の窓を帯（各画面の左上、幅 40%）の下に置かない。
- 包みを強制終了すると、帯は 2 秒以内に消えるが、走りと、机またはその申し込みは残りうる。残った走りを自分で止め、机を片付ける（識別の求め方は `doc/impl-watch.md` 4 節）。どちらが残ったかは `areka-impl-watch.exe status` の `test:` の行で見る。

```powershell
$id = Split-Path -Leaf (git rev-parse --show-toplevel)
# 机を持っている
& "$env:AREKA_IMPL_WATCH_HOME\areka-impl-watch.exe" return --id $id --desk test
# 申し込みが並んでいるだけ
& "$env:AREKA_IMPL_WATCH_HOME\areka-impl-watch.exe" cancel --id $id
```

## 実装とレビューの確かめの道具

実装とレビューでくり返す確かめには、次の 3 本の道具を使う。どれも作業木の根で、`pwsh -NoProfile -File` の形で呼ぶ。例のパスは PowerShell の書き方である。Bash から呼ぶときは、`\` を `/` に替える。引数の細かい決まりは、各スクリプトの冒頭の説明に在る。

| 使う場面 | 道具 |
|---|---|
| テストが誤りを捕まえるかを見る。コードを手で壊して戻さない | `tools/impl-check-break.ps1` |
| 自分の変更が足した警告を見る。`cargo check` の出力を自分で絞り込まない | `tools/impl-check-warnings.ps1` |
| 全体テストで赤になったテストが、毎回赤になるか、ときどき赤になるかを、直す前に見る。`cargo test -p` で建て直さない | `tools/impl-check-rerun.ps1` |

終了コードの意味は 3 本でそろえてある。

| 終了コード | 壊して戻す道具 | 警告の道具 | 回し直しの道具 |
|---|---|---|---|
| 0 | テストが赤になった（誤りを捕まえた）。`-Restore` では、戻したか、残りが無かった | 新しい警告が無い | 記録に赤が無い、または回し直しがすべて緑 |
| 2 | テストがすべて緑だった（誤りを捕まえなかった） | 新しい警告が在る | 回し直しで 1 回以上赤になった |
| 1 とそのほか | 確かめられなかった。理由が 1 行目か項目の行に出る | 同じ | 同じ |

出力は 10 行以内で、全文は `log: ` の行に出るフォルダ（`target\impl-check\` の下）に残る。

### 1 か所を壊して、テストが赤になるかを見る

先に、同じ引数に `--no-run` を足して建てる（引数の中に 2 つ目の `--` が在れば、その前に足す）。時間の上限（既定は 480 秒）は 2 回のビルドとテストの合計に掛かり、冷えたビルドは収まらないことがある。

```powershell
cargo test --locked -p <クレート> <テストの名前> --no-run
pwsh -NoProfile -File tools/impl-check-break.ps1 -Path crates/<クレート>/src/lib.rs -Find "a + b" -Replace "a - b" -- -p <クレート> <テストの名前>
```

改行、引用符、`/` で始まる文字列を含むときは、ファイルで渡す。末尾の改行も比べるので、`-NoNewline` を付けて書く。

```powershell
@'
fn join() -> &'static str {
    "/a"
'@ | Set-Content -NoNewline target\find.txt
@'
fn join() -> &'static str {
    "/b"
'@ | Set-Content -NoNewline target\replace.txt
pwsh -NoProfile -File tools/impl-check-break.ps1 -Path crates/<クレート>/src/lib.rs -FindFile target\find.txt -ReplaceFile target\replace.txt -- -p <クレート> <テストの名前>
```

- 呼び手のツールの時間切れを、道具の上限より長くする。`-TimeoutSec` で上限を延ばすときは、バックグラウンドで呼ぶ。
- 動いている間は、同じ作業木で別の cargo を走らせない（壊したコードを建ててしまう）。`cargo clean` もしない（元の写しが消える）。
- 動いている間は、対象のファイルを編集しない。壊した後に編集した中身は `edited: ` の行に出るファイルに残るが、対象のファイルは壊す前の中身に戻り、道具は 1 で終わる。
- `the tests stayed green, but nothing was rebuilt` で 1 になるのは、壊したクレートを使わないテストを指定したときと、テストが実行時に読むだけのファイルを壊したときである。前者はテストの指定を直す。後者はこの道具では確かめられない。

#### 強制終了された後に戻す

`cargo clean` より先に、次を走らせる。元の写しは `target\impl-check\pending\` に在り、消すと戻せない。

```powershell
pwsh -NoProfile -File tools/impl-check-break.ps1 -Restore
```

戻すと `recovered: <ファイル>`、残りが無ければ `nothing to restore` が出る。`-Restore` を忘れても、次の起動が壊す前に戻す。強制終了の後にテストのプロセスが残っていると、それが終わるまで次のリンクが失敗することがある。

強制終了の後にファイルが編集されていると、道具はどちらも書き換えずに、`not restored: ...; compare the two, ...` を出して 1 で終わる。次の順に直す。

1. 元の写しと今のファイルを比べる。今のファイルには、道具が壊した 1 か所と、その後の編集が入っている。

   ```powershell
   git diff --no-index target\impl-check\pending\original.bin <ファイル>
   ```

2. 編集を残すなら、壊した 1 か所だけを手で直す。`the copy is damaged or gone` と出たときも、写しを使わずに手で直す。編集が要らなければ、写しの中身を書き戻す。`Copy-Item` は使わない。古い更新時刻も写るので、cargo が建て直さず、壊したコードのテストが走り続ける。

   ```powershell
   Get-Content -AsByteStream -Raw target\impl-check\pending\original.bin | Set-Content -AsByteStream <ファイル>
   ```

3. 残りを消し、テストが緑になることを見る。

   ```powershell
   Remove-Item -Recurse target\impl-check\pending
   cargo test --locked -p <クレート> <テストの名前>
   ```

### 新しい警告だけを見る

生成された束縛のファイルの外に出た警告を、すべて新しい警告と数える。前の状態とは比べない。

```powershell
pwsh -NoProfile -File tools/impl-check-warnings.ps1 -Package dola
pwsh -NoProfile -File tools/impl-check-warnings.ps1
pwsh -NoProfile -File tools/impl-check-warnings.ps1 -Package areka-shiori-host -I686
```

1 行目は指定したクレートだけ、2 行目はワークスペース全体、3 行目は 32 ビット向けを検査する。どれもテストのコードを含む。

- ワークスペース全体の検査は、ビルドの成果物が在れば約 1 分、無ければ約 16 分かかる。バックグラウンドで呼ぶ。
- 生成された束縛のファイルの警告は数えない。全部が `excluded.txt` に残る。
- cargo 自身の警告（`Cargo.toml` の書き方など）も数えない。`check.err.log` に残る。
- `-Package` には、このリポジトリのクレートだけを渡す。crates.io のクレートは、cargo が警告を隠すので、警告が在っても 0 件になることがある。
- 既定で無効の機能（feature）の中のコードは検査しない。

### 全体テストで赤になったテストを回し直す

全体テストは排他テストの机を取って回し（`doc/impl-watch.md`）、標準出力と標準エラーを `target\` の下の 1 つのファイルに保存する。次の 2 つの形は、全体テストの終了コードをそのまま返す。

Bash:

```bash
mkdir -p target && pwsh -NoProfile -File tools/test-all.ps1 -Format -License > target/full-test.log 2>&1
```

PowerShell:

```powershell
cmd /d /c 'pwsh -NoProfile -File tools/test-all.ps1 -Format -License > target\full-test.log 2>&1'; exit $LASTEXITCODE
```

赤が在れば、保存したファイルと回数を渡す。1 本ずつ走るので、長くなるときはバックグラウンドで呼ぶ。

```powershell
pwsh -NoProfile -File tools/impl-check-rerun.ps1 -Log target\full-test.log -Times 5
```

- 全体テストを始めてから回し直しが終わるまで、同じ作業木で建て直さない。全体テストの後の建て直しは `rebuilt after the log` などの理由で断られるが、途中の建て直しは道具が見つけられない。
- 赤を直した後は、この道具を使わない。建て直しが要るので、落ちたテストだけを `cargo test -p <クレート> <テストの名前>` で回す。
- 全体テストをもう一度回すときは、別のファイルに保存する。同じファイルに書くと、1 回目の赤の記録が消える。
- 並列で走るときだけ起きる赤は、回し直すと緑になりうる。すべて緑でも、原因が無くなったとは限らない。

窓を出すテスト（名前が `gui_` で始まるテストなど）は、排他テストの机を持ち、`-DeskHeld` を付けたときだけ走る。画面に窓が出るので、帯の道具で包む。主の会話は `-Desk` で机を取る。番を待つので、バックグラウンドで呼ぶ。

```powershell
pwsh -NoProfile -File tools/real-run.ps1 -Desk "rerun gui tests" -- pwsh -NoProfile -File tools/impl-check-rerun.ps1 -Log target\full-test.log -Times 5 -DeskHeld
```

主の会話が机を持つときは、`-Desk` を省く。マージの机を持つ間（`/kiro-complete` の途中）は `-Desk` が断られるので、先に `request --desk test` で排他テストの机を取り、この形で呼ぶ。

```powershell
pwsh -NoProfile -File tools/real-run.ps1 -- pwsh -NoProfile -File tools/impl-check-rerun.ps1 -Log target\full-test.log -Times 5 -DeskHeld
```

`real-run: ` で始まる行が出たときの 90 と 91 は、帯の道具の終了コードである（「[マウスかキーボードを奪う走りに帯を付ける](#マウスかキーボードを奪う走りに帯を付ける)」）。
