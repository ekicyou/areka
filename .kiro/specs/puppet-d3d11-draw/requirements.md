# Requirements Document

## Project Description (Input)
困っているのは、nijilive のパペットをシェルに使いたいゴーストの作者と、パペットのシェルの一揃い（`puppet-*`）を作る areka の開発者である。nicxlive は絵を描かず、描画の命令の列と共有バッファを渡すだけなので、描くのはホストの仕事になる。areka の描画は D2D だけで、変形したメッシュとステンシルのマスクを描けない。D3D11 の装置は D2D の下地にだけ使っており、シェーダーも頂点の描画も 1 つも無い。

変えたいこと: `nicxlive`（`nicxlive-rs` の安全な API）が渡す命令の列を D3D11 でテクスチャへ描き、その絵を今の D2D の描画の木の 1 つの節として合成する。ブレンド 4 種（Normal・Multiply・LinearDodge・ClipToLower）・ステンシルのマスク・DynamicComposite を描き、DynamicComposite の中のマスクの行列のずれを areka の側で補正する。バルーン・DPI の倍率・当たり判定は今の仕組みのまま使えるようにする。残りのブレンド・シェルとしての読み込み・パーツごとの当たり判定は、下流の spec が受け持つ。詳細は `brief.md`。

## Introduction
この spec は、パペットのシェルの描く部分を作る。上流の `nicxlive-rs` が渡す 1 フレームの命令から 1 枚の絵を作り、窓に出すところまでを受け持つ。読み手は開発者と、下流の `puppet-blend-full`・`puppet-shell`・`puppet-hit-id` を回すセッションである。

利用者がパペットを選べるようになるのは `puppet-shell` からである。この spec の成果は、公開のモデル Midori・Aka・Arch-chan を確かめ用のプログラムで描いて確かめる。

`brief.md` で決まらなかった所は 2026-12-30 の討議で決めた。決めた中身と理由は末尾の「討議で決めたこと」に在る。

この文書で使う言葉:

- **パペットの描き手**: この spec が作る物の全体。nicxlive のテクスチャのホストと、命令の列を描く部分と、描いた絵を描画の木へ渡す部分を含む。
- **呼び手**: パペットの描き手を使う側。この spec の間は確かめ用のプログラムとテスト、後では `puppet-shell` が当たる。
- **パペットの節**: パペットの絵を載せる、wintf の描画の木の 1 つの節。
- **メインの描き先**: 1 体のパペットの、1 フレームの絵ができあがるテクスチャ。
- **合成の描き先**: BeginDynamicComposite から EndDynamicComposite までの間に描くテクスチャ。
- **マスクの元**: ApplyMask の相手のパーツ。描いた形がマスクになる。
- **マスクの中身**: BeginMaskContent から EndMask までの間に描くパーツ。
- **参照のホスト**: nicxlive に付いてくる Unity と WebGL の描き手。
- **参照の絵**: 開発者の側のソフトウェアの描画で作った PNG（`midori-default-maskfix.png` など）。

## Boundary Context
- **In scope**:
  - 命令 7 種（DrawPart・BeginDynamicComposite・EndDynamicComposite・BeginMask・ApplyMask・BeginMaskContent・EndMask）を描くこと。
  - ブレンドの 4 種、相手がパーツで dodge でないステンシルのマスク、DynamicComposite。
  - nicxlive のテクスチャのホスト（作成・更新・解放）。
  - 描いた絵を D2D の描画の木の節として合成すること。
  - DynamicComposite の中のマスクのずれの補正と、上流への issue の文面の下書き。
  - 描画の装置を失ったときの作り直し。
  - 残りの描き方に当たったときの代わりの描き方と記録。
- **Out of scope**:
  - 残りのブレンド 15 種・多段のブレンド・emission と bump・Mask の種類のマスク・dodge のマスク・ステンシルを使わないマスクの区間（`puppet-blend-full`）。
  - シェルの読み込みと `\s[N]`・どのパペットをいつ描くか・Tick の回し方・窓の大きさと原点（`puppet-shell`）。
  - パーツごとの当たり判定と collision の名前（`puppet-hit-id`）。
  - パペットの読み込みと変形・命令の列を作ること（`nicxlive-rs`）。
  - nicxlive のフォーク・差し替え・`[patch]` と、上流への issue の投稿。
  - 別の合成のスワップチェーンや Visual をパペットのために立てること。CPU で描くこと。
  - 頂点と deform の、変わった所だけを GPU へ上げること（測ってから別に決める）。
- **Adjacent expectations**:
  - `nicxlive-rs` は、命令の列・共有バッファ・テクスチャのハンドルを命令の窓の中で借用として渡す。命令の位置と数が共有バッファに収まることと、インデックスの値の範囲は `nicxlive` が確かめ済みである。この spec は `nicxlive-rs` の設計（未実装）の API を前提に書いた。
  - `nicxlive` は 1 つのスレッドからしか使えず、1 つの Renderer に読める Puppet は 1 つである。2 体を表示するときは、呼び手が Renderer を 2 つ作る。
  - 呼び手は、Tick に実際の経過時間を丸めずに渡す。パペットの描き手は時刻を決めない。
  - wintf は、描画の木・合成の色空間・画素の読み戻し・装置の失いの知らせを今の形で持つ。この spec が wintf に足す物は、無いか、最小にする（今の節の中身の型で、外で描いた絵を載せられる見込みである）。
  - 下流の `puppet-blend-full` は、この spec の描き先の作り方と D2D への合成をそのまま使い、「代わりの描き方」を本来の描き方へ置き換える。
  - 下流の `puppet-hit-id` は、この spec が使う頂点の位置（補正の後の位置を含む）と同じ三角形で ID を描く。

## Requirements

### Requirement 1: パペットの絵を描画の木の節として出す
**Objective:** As a パペットのシェルを作る開発者, I want パペットの絵が描画の木の 1 つの節になること, so that 重ね順・バルーン・DPI の倍率を作り直さずに使える

#### Acceptance Criteria
1. When 呼び手が 1 フレームの命令の列を渡して描かせたとき, the パペットの描き手 shall その命令の列の絵を 1 枚作り、パペットの節の中身にする。
2. When パペットの節の中身が新しくなったとき, the 窓 shall 次の画面の更新で新しい絵を出し、前の絵の画素を残さない。
3. The パペットの節 shall 同じ窓のほかの節と、描画の木の順のとおりに重なる（後の節がパペットの手前、前の節がパペットの奥に出る）。
4. When 呼び手がパペットの節に位置・切り抜き・不透明度を指定したとき, the 窓 shall 画像の節と同じ決まりで、その指定をパペットの絵に当てる。
5. The パペットの描き手 shall パペットのために窓の Visual とスワップチェーンを増やさない。wintf が今持っている、更新の多い節を自動で描画面の持ち主へ上げる働きは変えない。
6. While パペットの節の中身が変わらない間, the パペットの描き手 shall 命令の列を描き直さない。
7. When パペットの節が木から外れるか、窓が閉じたとき, the パペットの描き手 shall その節に載せるために自分で作った GPU の資源を解放する。nicxlive が作らせたテクスチャは、Renderer の後始末で消える（Requirement 7 の 7）。

### Requirement 2: 頂点と画素の描き方
**Objective:** As a ゴーストの作者, I want パーツの位置と色が nijilive の道具で見た物と同じこと, so that モデルを areka 用に直さずに済む

#### Acceptance Criteria
1. When DrawPart を描くとき, the パペットの描き手 shall 頂点の位置を `vertex + deform - origin` に `renderMatrix * modelMatrix` を掛けて求め、射影・パペットの拡大・移動を別に掛けない。
2. The パペットの描き手 shall 命令を nicxlive が出した順に描き、深度の試験をせず、裏返った三角形も描く。
3. When DrawPart を描くとき, the パペットの描き手 shall albedo のテクスチャを双線形の補間（縮小のときは下の 8 のミップも使う）で読み、色を `screenColorize(tex.rgb, tex.a) * tint * opacity`、α を `tex.a * opacity` にする。`screenColorize(rgb, a)` は `1 - (1 - rgb) * (1 - screenTint * a)` である。
4. If 画素の UV が 0 から 1 の範囲の外に在る, then the パペットの描き手 shall その画素のテクスチャの値を透明（色も α も 0）として扱う。
5. When 同じパーツの DrawPart が続けて 2 回出たとき, the パペットの描き手 shall 2 回とも描く。
6. If DrawPart の「描ける印」が無いか、albedo の枠にテクスチャが無いか、インデックスが 0 個である, then the パペットの描き手 shall その DrawPart を描かずに次の命令へ進む。
7. The パペットの描き手 shall パーツの縁に多重サンプリングの平滑化をかけず、縁の滑らかさをテクスチャの α に任せる。
8. When モデルのテクスチャ（描き先でもステンシルでもない物）が更新されたとき, the パペットの描き手 shall 縮小用のミップを GPU で作り、パーツを縮めて描くときに使う。合成の描き先にはミップを作らない。
9. Where 呼び手がミップを使わない設定を選んだとき, the パペットの描き手 shall 元の大きさの絵だけを双線形の補間で読む。参照の絵との照合はこの設定で描く。

### Requirement 3: ブレンドの 4 種
**Objective:** As a ゴーストの作者, I want 公開のモデルが使うブレンドが正しく出ること, so that 影・光・瞳が描いた意図のとおりに見える

#### Acceptance Criteria
1. When ブレンドの種類が 0（Normal）の DrawPart を描くとき, the パペットの描き手 shall 色と α を `s + d * (1 - sα)` にする。`s` は Requirement 2 の 3 の出力、`d` は描き先の今の値、`sα` と `dα` はそれぞれの α である。
2. When ブレンドの種類が 1（Multiply）の DrawPart を描くとき, the パペットの描き手 shall 色を `s * d + d * (1 - sα)`、α を `sα * dα + dα * (1 - sα)` にする。
3. When ブレンドの種類が 7（LinearDodge）の DrawPart を描くとき, the パペットの描き手 shall 色を `s + d * (1 - s)`、α を `sα + dα * (1 - sα)` にする。
4. When ブレンドの種類が 17（ClipToLower）の DrawPart を描くとき, the パペットの描き手 shall 色を `s * dα + d * (1 - sα)`、α を `sα * dα + dα * (1 - sα)` にする。
5. While 合成の描き先へ描いている間, the パペットの描き手 shall 式の `d` に、その合成の描き先の中に積もった値だけを使う。
6. The テスト shall 4 種のブレンドのそれぞれを、`dα` が 0・途中・1 の下地で描き、式の値と 1 チャネル 8 ビットで ±1 の差に収まることを確かめる。

### Requirement 4: マスク
**Objective:** As a ゴーストの作者, I want マスクで切った瞳や影がはみ出さないこと, so that 目を閉じたときや顔を動かしたときに絵が崩れない

#### Acceptance Criteria
1. When BeginMask が来たとき, the パペットの描き手 shall 今の描き先のマスクを空にする。
2. When 相手がパーツで dodge でない ApplyMask が来たとき, the パペットの描き手 shall マスクの元のテクスチャの α が `maskThreshold` より大きい画素をマスクに足し、描き先の色と α を変えない。
3. When BeginMask から BeginMaskContent までに ApplyMask が 2 つ以上来たとき, the パペットの描き手 shall マスクの元の形を全部合わせた範囲をマスクにする。
4. While BeginMaskContent から EndMask までの間, the パペットの描き手 shall マスクの範囲の中の画素だけを描く。
5. When EndMask が来たとき, the パペットの描き手 shall 後に続く DrawPart をマスク無しで描く。
6. The パペットの描き手 shall `maskThreshold` での画素の捨てをマスクの元を描くときだけに行い、普通の DrawPart とマスクの中身では行わない。
7. When マスクの元のパーツに「描ける印」が無いとき, the パペットの描き手 shall そのパーツの形をマスクに使う。
8. The パペットの描き手 shall メインの描き先と合成の描き先のどちらでも、マスクを同じ決まりで描く。

### Requirement 5: DynamicComposite
**Objective:** As a ゴーストの作者, I want 重ねてから 1 枚にするパーツ（両目・髪の影）が正しく出ること, so that 半透明の影が二重に濃くならず、虹彩が白目からはみ出さない

#### Acceptance Criteria
1. When BeginDynamicComposite が来たとき, the パペットの描き手 shall 描き先を命令が示す合成の描き先へ切り替え、色・α・マスクを空にしてから、後に続く命令をそこへ描く。
2. When EndDynamicComposite が来たとき, the パペットの描き手 shall 描き先・描く範囲・マスクの状態を、対になる BeginDynamicComposite の前へ戻す。
3. The パペットの描き手 shall 合成の描き先を、テクスチャの v=0 の行が、描いた絵の上端（nicxlive のクリップの座標では y=-1 の側）に当たる向きで描く。
4. When 合成の描き先のテクスチャを albedo に持つ DrawPart が来たとき, the パペットの描き手 shall 合成の描き先に描いた絵を、ほかの DrawPart と同じ決まり（Requirement 2・3・4）で描く。
5. When BeginDynamicComposite が別の DynamicComposite の中で来たとき, the パペットの描き手 shall 入れ子の深さのとおりに描き先を切り替えて戻す。
6. While nicxlive が合成の描き先のテクスチャを解放していない間, the パペットの描き手 shall その中身をフレームをまたいで保つ。中身が変わらない DynamicComposite の命令を nicxlive が 2 フレーム目から省くためである。
7. While 描画の装置が在る間, the パペットの描き手 shall 呼び手が渡したフレームを、渡された順に 1 フレームも飛ばさずに描く。窓が隠れているなどで画面に出さないフレームも、合成の描き先の中身を最新に保つために描く。
8. If 命令の列を途中までしか描けなかった, then the パペットの描き手 shall 合成の描き先の中身を無効とみなし、Renderer の作り直しが要ることを呼び手へ知らせる。
9. When テストが `Aka.inx` をパラメータを変えずに 5 フレーム続けて描くとき, the パペットの描き手 shall DynamicComposite の命令が減ったフレームでも、減る前と同じ絵柄（合成のパーツの欠けが無い絵）を出す。

### Requirement 6: DynamicComposite の中のマスクのずれの補正
**Objective:** As a ゴーストの作者, I want 髪の影が顔に正しく落ちること, so that 影が消えて顔に平らな帯が出る不具合が areka では起きない

#### Acceptance Criteria
1. When 合成の描き先へ描いている間に、その合成に属さないパーツをマスクの元にする ApplyMask が来たとき, the パペットの描き手 shall マスクの元を、メインの絵の中でその合成の四角形に対して在る位置と同じ位置へ置き直してからマスクにする。
2. The パペットの描き手 shall その合成に属するパーツをマスクの元にする ApplyMask を、置き直さずに描く。属するかは、行列の比べで推し量らず、`nicxlive` の読み口（この Requirement の 9）が返す値で決める。
3. While メインの描き先へ描いている間, the パペットの描き手 shall マスクの元を置き直さない。ただし、合成の子をマスクの元にする ApplyMask では、上流が落とすパペットの拡大率と移動を補った位置でマスクにする。
4. If 合成の四角形が同じフレームの命令の列に無いか、面積が 0 で逆の変換を作れない, then the パペットの描き手 shall その区間のマスクの中身を描かず、次の命令へ進む。
5. When Midori を既定の状態で描くとき, the パペットの描き手 shall 髪の影を顔の上に描き、顔に平らな帯を出さない。
6. The パペットの描き手 shall 補正を 1 か所にまとめ、上流が直った後に、ほかの描き方を変えずに補正だけを外せるようにする。
7. When 固定した nicxlive のコミットが上流の直しを含む物に上がったとき, the テスト shall 赤になって、補正を外す時期が来たことを示す。
8. The パペットの描き手 shall 補正のために上流の nicxlive のソースを変えず、フォークも差し替えもしない。
9. The `nicxlive` と `nicxlive-sys` shall ApplyMask のマスクの元について、上流の行列のままでは今の描き先に合わないとき（今の合成に属さないとき、またはメインの描き先で合成の子を元にするとき）に、その元をメインの描き先へ置く行列を返す読み口を 1 つ持つ。合うときは「無し」を返す。この読み口はこの spec が足す。
10. When 上の 9 の読み口を足したとき, the `nicxlive` と `nicxlive-sys` shall `nicxlive-rs` の受け入れのテストを、書き換えずに全部通す（今ある公開の口の形と値を変えない）。

### Requirement 7: テクスチャと描き先
**Objective:** As a パペットの描き手を使う開発者, I want nicxlive が求めるテクスチャの作成・更新・解放が GPU の資源として扱われること, so that モデルを読むだけで描く用意ができる

#### Acceptance Criteria
1. When nicxlive がテクスチャの作成を求めたとき, the パペットの描き手 shall 求められた大きさと用途（普通・描き先・ステンシル）のテクスチャを GPU に作り、ハンドルを返す。
2. When nicxlive がテクスチャの更新を求めたとき, the パペットの描き手 shall 渡されたバイト列を、先頭の行をテクスチャの上端（v=0）として書く。ステンシル用のテクスチャへの更新は、何も書かずに成功を返す。
3. The パペットの描き手 shall 1・3・4 チャネルのテクスチャを受ける。3 チャネルは α を 1、1 チャネルは値を赤に入れて緑と青を 0・α を 1 として読む（WebGL の参照のホストと同じ）。
4. When nicxlive がテクスチャの解放を求めたとき, the パペットの描き手 shall 対応する GPU の資源を手放し、以後そのハンドルで描かない。
5. If テクスチャを作れないか更新できない（GPU の上限を超える大きさ・メモリの不足など）, then the パペットの描き手 shall 失敗を nicxlive のホストの誤りとして返し、理由と大きさを記録に残し、そのパペットの全体が描けないことを呼び手へ知らせ、プロセスを落とさない（ホストが失敗した Renderer は後始末しか受けない）。
6. When 描く大きさが変わったとき, the パペットの描き手 shall 次のフレームから新しい大きさで描く。
7. When Renderer の後始末が済んだとき, the パペットの描き手 shall その Renderer のために作ったテクスチャを 1 つも残していない。
8. If 命令が、作っていないか解放済みのハンドルを指している, then the パペットの描き手 shall その命令を描かずに記録を残し、次の命令へ進む。

### Requirement 8: 色と α
**Objective:** As a ゴーストの作者, I want パペットの色が元の絵と同じに見えること, so that 今の画像のシェルと並べても色がずれない

#### Acceptance Criteria
1. The パペットの描き手 shall テクスチャのバイトの値をそのまま 0 から 1 の値として読み、パペットの中のブレンドをその値のままで計算し、sRGB と線形の変換を挟まない。
2. The パペットの描き手 shall できあがった絵を、α 掛け済みの sRGB の素材として描画の木へ渡す。
3. While 窓の合成の色空間が `u8`（既定）の間, the 窓 shall 不透明度 1・等倍で置いたパペットの絵の不透明な画素を、メインの描き先の画素と 1 チャネル ±1 の差で出す。
4. While 窓の合成の色空間が `f16`（`areka.compose,f16`）の間, the 窓 shall パペットの絵を、同じ画素を持つ sRGB の画像の節と同じ色で出す。
5. The パペットの絵の、パーツが 1 つも描かれなかった画素 shall 色も α も 0 である。
6. The パペットの描き手 shall 窓の合成の色空間を呼び手から受け取り、色空間が変わったときは新しい色空間に合わせて絵を載せ直す。

### Requirement 9: まだ描けない描き方の扱い
**Objective:** As a ゴーストの作者, I want `puppet-blend-full` が入る前でも、まだ描けない機能を使うモデルでプロセスが落ちないこと, so that 何が描けていないかを記録で知りながら使える

#### Acceptance Criteria
1. If DrawPart のブレンドの種類が Requirement 3 の 4 種でない, then the パペットの描き手 shall その DrawPart を Normal で描く。
2. If DrawPart が多段のブレンドの印を持つ, then the パペットの描き手 shall 印を無視して 1 段で描く。
3. If DrawPart の emissive か bump の枠にテクスチャが在る, then the パペットの描き手 shall albedo だけを描く。枠にテクスチャが在るかはハンドルの有無で決め、テクスチャの枚数の値では決めない。
4. If マスクの区間が、Mask の種類の相手・dodge の相手・ステンシルを使わない印のどれかを含む, then the パペットの描き手 shall その区間の中身をマスク無しで描く。
5. When 上の 1 から 4 のどれかに当たったとき, the パペットの描き手 shall 機能の名前と値を警告の記録に残す。同じパペットの同じ機能と値の組では、読み込みごとに 1 回だけ残す。
6. If Begin と End の対が合わない命令の列か、描き先にしているテクスチャ自身を読む DrawPart が来た, then the パペットの描き手 shall 合わない命令だけを飛ばして記録を残し、残りを描く。
7. When Midori を描くとき, the パペットの描き手 shall 上の 5 の記録を 1 件も残さない。

### Requirement 10: 大きさ・DPI の倍率・クリック透過
**Objective:** As a 利用者, I want 画面の拡大率が違ってもパペットがぼけず、透明な所のクリックが下の窓へ通ること, so that 今のシェルと同じ感覚で使える

#### Acceptance Criteria
1. When 呼び手が描く大きさを物理ピクセルで渡したとき, the パペットの描き手 shall その大きさのメインの描き先へ描き、描画の木へ 1 画素を 1 物理ピクセルとして載せる（描いた後で伸び縮みさせない）。
2. When 窓の DPI の倍率が変わり、呼び手が新しい大きさとパペットの拡大率を渡したとき, the パペットの描き手 shall 新しい大きさで描き直し、前の大きさの絵を引き伸ばしたまま残さない。
3. If 呼び手が幅か高さに 0 を渡した, then the パペットの描き手 shall nicxlive のフレームを始めずに空の絵として扱い、プロセスを落とさない（nicxlive は大きさ 0 のフレームを断る）。
4. When 当たり判定とクリック透過が窓の 1 画素の α を読むとき, the 窓 shall パペットの絵を合成した後の α を返す。α が 128/255 以上の画素だけが当たる今の決まりは変えない。
5. When 呼び手が窓の絵を、面の書き出しと同じ口（`enqueue_surface_read`）で読み戻すとき, the 窓 shall パペットの絵を含む絵を返す。
6. The パペットの節 shall パーツの名前や番号を当たり判定へ渡さない（`puppet-hit-id` が受け持つ）。

### Requirement 11: ほかの描画との共存
**Objective:** As a 利用者, I want 2 体のパペットとバルーンが同時に出ていても絵が乱れないこと, so that 本体と相方の両方がパペットのゴーストを使える

#### Acceptance Criteria
1. The パペットの描き手 shall wintf が持つ描画の装置を使い、別の D3D11 の装置を作らない。
2. While パペットを描いている間, the パペットの描き手 shall D2D の描画と装置の状態を奪い合わず、パペットの前後に描いた文字・画像・バルーンの画素を、パペットが無いときと同じに保つ。
3. When 2 体のパペットを 2 つの窓で交互に描くとき, the パペットの描き手 shall どちらの絵も、1 体だけで描いたときと同じにする。
4. When 1 つの窓に 2 つのパペットの節が在るとき, the パペットの描き手 shall それぞれの節にそれぞれのパペットの絵を出す。
5. The パペットの描き手 shall 命令の列と共有バッファの借用を、命令の窓の外へ持ち出さない。
6. The パペットの描き手 shall 描画をすべて GPU で行う。
7. When 開発者が Midori の 1 フレームの時間を測るとき, the この spec の記録 shall 測った機械・描いた大きさ・1 フレームの CPU の時間・GPU の時間・テクスチャの使用量を残す（合否の基準は置かない）。

### Requirement 12: 装置を失ったときと失敗したとき
**Objective:** As a 利用者, I want ドライバの更新やスリープの後もパペットが戻ること, so that areka を起動し直さずに済む

#### Acceptance Criteria
1. When 描画の装置が失われたとき, the パペットの描き手 shall 前の装置の資源をすべて手放し、新しい装置ができるまで描かずに待つ。
2. When 新しい装置ができたとき, the パペットの描き手 shall 描き直しに Renderer の作り直しとモデルの読み直しが要ることを呼び手へ知らせる。
3. When 呼び手が Renderer を作り直してモデルを読み、同じパラメータの値で 1 フレーム進めて描かせたとき, the パペットの描き手 shall 読み込みの直後に同じ手順で描いた絵と同じ絵を出す（合成の描き先の中身を含む）。
4. While 装置が無い間, the パペットの描き手 shall 描く頼みを失敗として返し、プロセスを落とさない。
5. If 描画の呼び出しが装置の失いでない理由で失敗した, then the パペットの描き手 shall 理由を記録に残し、窓には前に描けた絵を残す。同じ失敗が続く間は、記録を 1 回だけ残す。
6. If パペットを描けない, then the 窓のほかの節 shall 今までどおり描かれる。
7. If 描画の装置の機能の水準がパペットのシェーダーに足りない（10_0 より低い）, then the パペットの描き手 shall パペットを描かずに理由を記録に 1 回残し、呼び手へ失敗を返す。

### Requirement 13: 参照の絵との照合
**Objective:** As a areka の開発者, I want 公開のモデルの絵が参照の絵と合うこと, so that 描き方の解釈の誤りを下流へ持ち込まない

#### Acceptance Criteria
1. When 開発者が Midori を既定・両目を閉じる・表情と姿勢を変える、の 3 状態で描くとき, the パペットの描き手 shall 参照の絵と同じ絵を出す。
2. The 照合 shall 「同じ絵」を次の 2 つで判じる: ⑴ 参照の絵と同じ大きさ・同じパラメータで描き、4 チャネルの差がどれも 8 以下の画素が全体の 99% 以上である。⑵ 開発者が 2 枚を並べて見て、欠け・はみ出し・色の違いが無いと認める。⑴ の数字は仮の値で、実装で差を測って決め直す。
3. The リポジトリ shall 3 状態のパラメータの値・Tick の回数と経過秒・描く大きさ・参照の絵を、同じ照合をくり返せる形で持つ。
4. When 開発者が Aka と Arch-chan を既定の状態で描くとき, the パペットの描き手 shall 描き終わるまで失敗を返さず、開発者が見てパーツの欠け・位置のずれ・マスクのはみ出しが無い絵を出す。
5. The 照合に使うモデル shall `nicxlive-rs` が決めた一覧と置き場から取り寄せ、git に置かない。
6. If 照合に要るモデルか参照の絵が手元に無い, then the 照合 shall 黙って飛ばさずに、足りない物の名前と取り寄せ方を示して失敗する。
7. The テスト shall ブレンド・マスク・DynamicComposite・UV の範囲の外・補正の決まりを、モデルの取り寄せが要らない小さい命令の列で 1 つずつ確かめる。
8. The リポジトリ shall Midori を描いた参照の絵に、CC BY 4.0 のクレジット（Design & Rigging: seagetch・元の場所・描いた絵であること）を付ける。
9. The 確かめ用のプログラム shall Tick に実際の経過時間を渡してパペットを窓に出し、バルーンに当たる D2D の節を手前に重ねて見せる。
10. If 開発者の側に参照の絵かパラメータの値が残っていない, then the この spec の実装 shall 3 状態の値を決め直し、この Requirement の 7 のテストが緑で、開発者が見て認めた絵を、以後の照合の参照の絵にする。

### Requirement 14: 上流への issue の下書き
**Objective:** As a areka の開発者, I want マスクのずれを上流へ伝える文面が用意されていること, so that 内容を確かめてすぐに投稿でき、直れば補正を外せる

#### Acceptance Criteria
1. The この spec shall DynamicComposite の中のマスクのずれについて、上流（https://github.com/nijigenerate/nicxlive ）へ出す issue の文面を spec のフォルダに英語で置く。
2. The issue の文面 shall 起きること・再現の手順（モデル・コミットの番号・パラメータ）・マスクの元と中身の座標の実測の値・原因と見ているコードの場所・直し方の案を含む。
3. When 文面を書くとき, the この spec の実装 shall そのとき固定しているコミットで不具合が残っていることを、実測で確かめてから書く。
4. The この spec の実装 shall 開発者の承認を得るまで issue を投稿しない。
5. If そのとき固定しているコミットで不具合が直っていた, then the この spec の実装 shall 補正も下書きも作らず、直ったコミットの番号を開発者へ報告する。

### Requirement 15: 今の動きと依存を変えない
**Objective:** As a areka の利用者と wintf を使う開発者, I want パペットを使わない人に影響が出ないこと, so that 今のシェルと、crates.io の wintf をそのまま使い続けられる

#### Acceptance Criteria
1. While パペットの節が 1 つも無い間, the 窓 shall この spec の前と同じ画素を出し、パペットの描き手は GPU の資源を作らない。
2. The この spec shall areka の利用者がパペットを選ぶ口（`descript.txt` のキー・設定・起動の引数）を足さない。
3. The `wintf` shall `nicxlive` と `nicxlive-sys` に依存せず、C++ のコンパイラ無しでビルドできるままである。
4. The この spec の成果物 shall `x86_64-pc-windows-msvc` と `aarch64-pc-windows-msvc` でビルドとリンクが通る。
5. When 開発者が全体テスト（`tools/test-all.ps1 -Format -License`）を回すとき, the areka のワークスペース shall 緑で終わる。
6. The パペットの描き手のテスト shall 画面に窓を出さずに画素を確かめる。小さい命令の列の画素のテストは WARP で回してよい（許容差 ±1）。窓を出す確かめは、テストとは別の確かめ用のプログラムで行う。
7. The steering（`tech.md`・`structure.md`） shall パペットの描き手の役割・置き場・依存の向きと、画素のテストに使う装置の決まりを書く。

## 討議で決めたこと

2026-12-30 の討議で、12 件を推奨案どおりに決めた。

1. **参照の絵**: 実装の最初のタスクで、開発者に PNG 3 枚・パラメータの値・大きさ・Tick の回数を出してもらう。残っていなければ Requirement 13 の 10 の道を採る。
2. **マスクの元が合成に属するかの見分け**: この spec が `nicxlive-sys` の shim と `nicxlive` に読み口を 1 つ足す。行列の比べでは、`Composite` でない合成の節で見分けられない。設計の討議で、真偽でなく「メインの描き先へ置く行列」を返す形に決めた（入れ子の合成で要るため）。`nicxlive-rs` の文書と上流のソースは変えない。
3. **装置を失った後**: Renderer の作り直しを呼び手に求める。モデルの読み直しだけでは、フレームの描き先 2 枚が古い装置のまま残る。物理の揺れは最初からになる。パラメータの値の入れ直しは `puppet-shell` が受け持つ。
4. **縮小の画質**: モデルのテクスチャにだけミップを作って使う。nicxlive の呼び返しはミップを渡さない（brief の「ミップは nicxlive の側」は当たらない）。参照の絵との照合はミップ無しで描く。
5. **テストの装置**: 小さい命令の列の画素のテストに WARP を許す。`tech.md` へ足す文は設計に書き、足すのは実装のときに行う。
6. **テクスチャを作れないとき**: そのパペットの全体を「描けない」とする。上流の決まりで、失敗した Renderer は続けて使えない。
7. **描画面の自動の上げ下げ**: 今の働きを変えない。窓いっぱいのパペットと、手前にほかの節が重なるパペットは、今の決まりで上がらない。
8. **色**: パペットの中はいつも sRGB の値のまま混ぜる。`f16` のときは、できあがった 1 枚だけを線形へ直す。参照のホスト（Unity・WebGL）も値のまま混ぜる。
9. **まだ描けない描き方**: ブレンドは Normal、マスクはマスク無し、emission と bump は無視で描き、記録を 1 回残す。Arch-chan は DrawPart 39 件のうち 36 件で emissive か bump の枠にハンドルが入る（`nicxlive-rs` の `research.md` 10 節）ので、崩れずに見えるかを実装で確かめる。
10. **平滑化と速さ**: 多重サンプリングはかけない。速さに合否の基準は置かず、測って残す。
11. **置き場**: 新しいクレート（`publish = false`）に置き、wintf は変えないか最小にする。
12. **細かい決まり**: 合成の四角形が無いか潰れているときは、その区間のマスクの中身を描かない（上流のコードを読む限り起きない）。issue の下書きは spec のフォルダに英語で置き、投稿は開発者の承認の後だけに行う。`nicxlive-rs` は未実装なので、`main` に入ったら API と命令の出方を突き合わせ直してから実装を始める。
