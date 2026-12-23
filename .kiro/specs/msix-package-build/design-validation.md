# 設計レビュー: msix-package-build

- レビューした日: 2026-12-23（`/kiro-validate-design`・非対話）
- 対象: `design.md`・`requirements.md`・`research.md`。`tools/` の今のスクリプト、`release.yml`、`areka-reactor`・`areka-session`・`areka-user-data`・`areka-kanade` のソースと突き合わせた。
- 確かめ方: ソースを読んだだけである。`pwsh` も Windows SDK も無い環境なので、スクリプトは 1 行も実行していない。

## 1. レビューの要約

設計は今の `package.ps1` の段と後始末に無理なく載り、要件 66 項目の対応先も揃っている。Windows でしか分からない値も、直す所と一緒に表になっている。直すべき大きな問題は 1 つで、完成品を移す途中で失敗したときに zip が残り得る。直しは関数 1 つと検査 1 つで済むので、判定は **GO** とする。

## 2. 重大な問題（1 件）

### 🔴 重大 1: 後始末が 1 つのファイルでつまずくと、完成品の zip が残る

- **問題**: 設計は「`Invoke-Cleanup` は変えない」とし、途中で落ちても移し終えた zip が消えると書く。今の `Invoke-Cleanup` は、仮のファイル → 完成品の順に 1 つのループで `Remove-Item` を呼ぶ。`$ErrorActionPreference` は `Stop` なので、1 つ消せないとそこで例外になり、残りの完成品は消えない。
- **起きる場面**: 段 `finalize` で zip と `.sha256` を移した後、`.msix` の移動がウイルス対策ソフトなどの掴みで失敗したとする。同じ `.msix` は仮のファイルとして最初の方で消す対象になり、同じ掴みで削除も失敗する。その結果、終了コードは 0 でないのに、完成品の名前の zip が残る。子の停止と環境変数・`PATH` の戻しも飛ぶ。
- **影響**: 要件 1.8（失敗したら zip も残さない）に反する。`-Check` の否（2）の後始末で起きれば、終了コードも 2 でなくなる見込みである（未実測）。今の zip だけの道にも同じ弱さは在るが、`-Msix` で移すファイルが 4 つから 8 つに増え、大きい物が加わるので起きやすくなる。
- **直し方**:
  1. `Invoke-Cleanup` をファイルごとの `try/catch` にし、完成品を仮のファイルより先に消す。消せなければ `$REMOVE_RETRY` と同じ回数だけ間を空けて試す。
  2. それでも残った物は絶対パスを印字し、残りの削除・子の停止・環境変数の戻しは最後まで進める。終了コードは変えない。
  3. `preflight` で前の完成品を消す所も、1 つ失敗しても残りを全部試してから、消せなかった物を挙げて止める。
  4. `package.selftest.ps1` に、共有なしで開いたファイルを仮のファイルに入れ、完成品と環境変数が片付くことを見る検査を足す。Windows での確かめの 3 番に、`finalize` の途中の失敗も足す。
- **要件**: 1.8・6.6
- **根拠**: `design.md` 111 行・369〜370 行、`tools/package.ps1` 120 行・208〜221 行・559〜565 行・779〜787 行。今の検査 `cleanup idempotent`（`tools/package.selftest.ps1` 185 行）は、消せないファイルを試していない。

## 3. 軽い指摘

1. **`install` が、信頼を確かめる証明書を取り違え得る**。`Test-DevCertTrusted` は手元の証明書の拇印を探すが、`Read-MsixInfo` は署名の有無しか返さない（`design.md` 582・595・610 行）。証明書を作り直した後に、前の証明書で署名した物を渡すと、確かめは通る。版が同じなら古い物と記憶を消し、その後の `Add-AppxPackage` が失敗する。「条件が揃わないときは記憶も残る」（601 行）が崩れる。
   → 渡された物の署名者の拇印を `Get-AuthenticodeSignature` の `SignerCertificate` から読み、その拇印を `LocalMachine\TrustedPeople` で探す。`sandbox` は、`in/` に入れる `.cer` の拇印と一致しなければ 3 で止める。このコマンドが `.msix` を読めるかは最初のタスクで測る。
2. **自動テストのソースも ASCII に限られる**。設計は「端末へ出す文は ASCII」と書くが、`encoding-check.ps1` の規則 A（17 行）は、コメント以外の字を全部 ASCII に限る。`msix.selftest.ps1` に `頬差分.pdn` をそのまま書くと、段 `encoding check` が失敗する。
   → 日本語の名前は `[char]0x…` か `` `u{…} `` で組み立てる、と設計のテストの節に書く。
3. **`Save-ScaledPng` へ移す範囲が書かれていない**。今の `Invoke-Seed` は、検査済みのバイトから絵を作り、`.tmp` に書いてから上書きしない `Move` で置く（`tools/app-icon.ps1` 115〜134 行）。
   → `Save-ScaledPng` は「縮めて、渡されたパスに書く」までとし、`.tmp`・`Move`・`FAIL write` の行は `Invoke-Seed` に残す、と書く。
4. **ソースを読む既定のパスの起点が決まっていない**。`Get-RequiredRuntime` は CI が `.` で読み込んで呼ぶので、今のフォルダに頼ると別の場所から呼んだときに失敗する。
   → `Get-ArekaVersion` と同じく `$PSScriptRoot` から組む。雛形と `priconfig.xml` も同じにする。
5. **道具の一覧の更新先が抜けている**。`tool-common.ps1` の先頭の説明と `.kiro/steering/structure.md` 19 行は、道具と関数を名前で並べている。
   → 前者は Modified Files に足す。後者は `/kiro-complete` で直す物として書いておく。
6. **`FRAMEWORK_FAMILY` を読む形が、今の行に当たらない**。設計は `const FRAMEWORK_FAMILY: PCWSTR = …` を「行の頭に合わせ」て読むと書くが、実物は `pub(crate) const …` で始まる（`runtime_check.rs` 16 行）。字のとおりに作ると 0 件になり、`-Msix` はいつも終了コード 3 で止まる。設計にある本物の 2 ファイルを読む自動テストが、この誤りを捕まえる。
   → 行の頭に `pub` か `pub(crate)` が付いても付かなくても当たる形、と書き直す。

## 4. 突き合わせて問題が無かった所

| 見た所 | 結果 |
|---|---|
| 関数の移動 | 移す関数が使う外の変数は `$DLL_DENY_PREFIXES` と `$LOG_MARKER_*` だけで、どちらも一緒に移る。呼び手は `package.ps1` と自分の検査だけである。`.` で読み込むので、段と検査から今までどおり見える |
| 構文木の検査 | 見ているのは `package.ps1` の `Step`・後始末の `try`・`Exit-Script` で、どれも移さない。`encoding-check.ps1` の規則 E が求める `Read-SamplePaths` も残る |
| zip だけの道 | 組み立て・圧縮・判定に触らない。変わるのは `BUILD-INFO.txt` の `script=` の行だけである。`release.yml` は zip と `.sha256` を名指しで見るので影響しない |
| 終了コード | 0〜3 の意味は今と同じ。3 で止まる検査は前の完成品を消す前に終わる |
| ログの置き場 | 入れ先に書けないと `%LOCALAPPDATA%\areka\profile\areka\logs\` に書く。仮想化されてもされなくても、`msix-app-identity` が LocalFolder へ移しても、Sandbox の中のスクリプトが探す範囲に入る |
| 目印の行 | 窓の行と挨拶の行は info、失敗の行は error で、ログのファイルの既定（info）に残る。色の制御文字は入らない。ファイル名は `areka-YYYY-MM-DD.log` で、設計の探し方に合う |
| `REQUIRED_RUNTIME` を読む形 | `api.rs` 59 行は設計の形に当たる。`runtime_check.rs` の側は軽い指摘 6 のとおり |

## 5. 良い点

- **`.msix` を判定済みの zip と突き合わせる形**。zip の判定を変えずに要件 1.4・6.1・6.3 を満たし、同梱物が増えても MSIX の側を直さずに済む。
- **Sandbox の判定をログのファイルだけで行う形**。別名で起こしたときに環境変数と標準出力が届くか（W5）に左右されず、日本語の目印を PowerShell 5.1 に持ち込まない。

## 6. 確かめていない事

次は Windows で回すまで分からない。設計の W の表に載っている物は番号で示す。

- PowerShell 7 から `Appx`・`PKI` を `-UseWindowsPowerShell` で使えるか（W15）。書き出せない鍵で `signtool` が署名できるか（できる見込み）。
- Sandbox の中で別名から起動でき、窓が開くか（W6）。`LogonCommand` が `LocalMachine` に証明書を入れられるか（W16）。
- 書き込み中のログを写せるか。areka は読み書きの共有で開くので、写せる見込みである。
- `msix-app-identity` が入る前の areka が、包まれた状態で起動しきるか（W7 を含む）。要件 8.2 の合格はこれに左右される。
- 重大 1 の後の終了コード。コードを読んだ上での見込みである。

## 7. 判定

**GO**

- **理由**: 今の仕組みとの食い違いや要件の抜けは無い。重大 1 は `Invoke-Cleanup` の中と自分の検査で直り、スクリプトの分け方も段の並びも変わらない。
- **次にすること**: 設計の討議で重大 1 の直しを `design.md` に入れ、軽い指摘 1〜6 を採るか決める。その後に `/kiro-spec-tasks msix-package-build` へ進む。重大 1 を入れずにタスクを作ると「`Invoke-Cleanup` は変えない」がそのまま実装の指示になるので、先に直す。
