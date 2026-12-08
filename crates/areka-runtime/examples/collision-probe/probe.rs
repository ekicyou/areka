use super::fixture::{ANCHOR_MARGIN_PX, BUST_RECT, HEAD_RECT, PLACEHOLDER_SIZE, REAL_BIND_IDS};
use super::ratio::{assert_expected_ratio, format_ratio};
use super::state::{ProbeBoot, ProbePhase};
use super::{
    BindSet, EmoPresenter, GetClientRect, GraphicsCore, PatternState, PresentCommand, RECT,
    ScaleRatio, TargetId, WindowHandle, World, WucGraphicsResource, hwnd_of, target_map,
};

// ---------------------------------------------------------------------------
// Probe boot system（GPU 到達→表示→期待 k ゲート→本番 resize→物理寸整合 assert）
// ---------------------------------------------------------------------------

/// GPU 資源到達フレームで surface1000 を表示し、期待 k ゲート・④ 描画一致 anchor・③ 物理寸整合 assert を
/// 駆動する probe 起動 system（`&mut World` 排他）。
///
/// フェーズ機械（`ProbePhase`）で「表示＋本番 resize」と「（次フレーム以降の）`GetClientRect` 検証」を
/// 分離する——`SetWindowPosCommand` は発行 tick の World 借用解放後に flush されるため（wintf `tick_bridge.rs` の `tick_one_frame`）、
/// 同 tick 内の `GetClientRect` は旧寸を返す。
pub(super) fn boot_probe_system(world: &mut World) {
    let phase = match world.get_non_send::<ProbeBoot>() {
        Some(b) => b.phase,
        None => return,
    };
    match phase {
        ProbePhase::WaitingAttach => attach_show_and_resize(world),
        ProbePhase::WaitingVerify => verify_physical_size_match(world),
        ProbePhase::Done => {}
    }
}

/// WaitingAttach: GPU 資源到達を待ち、表示→k ログ→期待 k ゲート→④ anchor→**物理寸**への本番
/// `resize_window_to`（戻り値 true を assert）を行って WaitingVerify へ進める。
fn attach_show_and_resize(world: &mut World) {
    let ready = world.get_resource::<GraphicsCore>().is_some()
        && world
            .get_resource::<WucGraphicsResource>()
            .map(|r| r.is_valid())
            .unwrap_or(false);
    if !ready {
        return;
    }

    let mut boot = world
        .remove_non_send::<ProbeBoot>()
        .expect("直上で存在確認済み");

    let target = target_map::shell_target(0);
    let Some((emo_world, atlas)) = boot.assets.take() else {
        tracing::error!("collision-probe: 装着アセットが空（想定外）— 中止");
        boot.phase = ProbePhase::Done;
        world.insert_non_send(boot);
        return;
    };

    boot.presenter.attach_target(
        target,
        boot.char_window,
        emo_world,
        atlas,
        // 作者基準 DPI は配置の準備が shell descript（`seriko.dpi`）から読んだ値（窓寸の k₀ と同じ出所）。
        boot.author_dpi,
    );

    boot.presenter.apply(
        world,
        PresentCommand::ShowSurface {
            target,
            surface_id: 1000,
            binds: BindSet::from_ids(REAL_BIND_IDS),
            pattern: PatternState::default(),
            reply: None,
        },
    );

    let Some(view) = boot.presenter.text_slot_view(target) else {
        tracing::error!(
            "collision-probe: 表示成立後に text_slot_view が None（surface1000 の表示に失敗）— 中止"
        );
        boot.phase = ProbePhase::Done;
        world.insert_non_send(boot);
        return;
    };
    let native = view.surface_size();
    let scale_f32 = view.scale();

    // 窓 resize 先の権威は `target_physical_size`（k 適用後の物理寸）。native 原寸（`surface_size`）へ
    // resize すると k≠1.0 で窓が原寸へ引き戻される。
    let physical = boot
        .presenter
        .target_physical_size(target)
        .expect("text_slot_view が Some ＝ applied/native_size 確定済みゆえ物理寸も確定している");
    // 実適用 k の厳密値（f32 の `scale()` は寸法・画素演算に使わない出口ビュー）。
    let applied = boot
        .presenter
        .applied_ratio(target)
        .expect("text_slot_view が Some ＝ applied 確定済み");

    boot.native_size = native;
    boot.physical_size = physical;

    // 実機サインオフはこの 1 行を grep して、その水準で適用された k と実表示物理寸を採取する。
    let k_text = format_ratio(applied);
    tracing::info!(
        k = %k_text,
        native_w = native.0,
        native_h = native.1,
        physical_w = physical.0,
        physical_h = physical.1,
        scale_f32,
        "collision-probe: k={k_text} native={}x{} physical={}x{}",
        native.0,
        native.1,
        physical.0,
        physical.1
    );

    assert_expected_ratio(applied);

    // ④ は描画証跡であって判定証跡ではない。
    assert_drawn_anchor(&boot.presenter, target, applied, native);

    let ok = areka_placement::follow::resize_window_to(
        world,
        boot.char_window,
        areka_placement::resolver::SizePx {
            w: physical.0 as i32,
            h: physical.1 as i32,
        },
        // 表示実寸への再スナップ＝毎フレーム再スナップと同一の経路。
        areka_placement::diag::PlacementRoute::Resnap,
    );
    assert!(
        ok,
        "collision-probe: resize_window_to が false（placeholder {PLACEHOLDER_SIZE}×{PLACEHOLDER_SIZE} → 物理寸 {}×{} への本番 resize 経路が不発）",
        physical.0, physical.1
    );
    tracing::info!(
        "collision-probe: 本番 resize 経路（resize_window_to）適用 — 次フレーム以降に GetClientRect で物理寸整合を検証"
    );

    boot.phase = ProbePhase::WaitingVerify;
    world.insert_non_send(boot);
}

/// WaitingVerify（本番 resize の次フレーム以降）: 実窓 `GetClientRect` が
/// [`EmoPresenter::target_physical_size`]（k 適用後の物理寸権威）と一致することを hard assert する
/// （③）。`WindowPos.size` ではなく実窓に対して行う（`WindowPos` は enqueue 時に bypass ミラー済みで偽緑になる）。
///
/// 期待側は native 原寸ではなく物理寸である——k≠1.0 で `surface_size()` と比べると、窓が原寸へ
/// 引き戻される欠陥を「正常」と誤判定する。
fn verify_physical_size_match(world: &mut World) {
    let mut boot = world
        .remove_non_send::<ProbeBoot>()
        .expect("直上で存在確認済み");

    let target = target_map::shell_target(0);

    let Some(physical) = boot.presenter.target_physical_size(target) else {
        tracing::error!(
            "collision-probe: WaitingVerify で target_physical_size が None（想定外）— 中止"
        );
        boot.phase = ProbePhase::Done;
        world.insert_non_send(boot);
        return;
    };
    let native = boot
        .presenter
        .text_slot_view(target)
        .map(|v| v.surface_size())
        .unwrap_or(boot.native_size);
    let applied = boot
        .presenter
        .applied_ratio(target)
        .unwrap_or(ScaleRatio::ONE);

    let Some(handle) = world.get::<WindowHandle>(boot.char_window).copied() else {
        tracing::error!(
            "collision-probe: char 窓に WindowHandle 未付与（GetClientRect 不能）— 中止"
        );
        boot.phase = ProbePhase::Done;
        world.insert_non_send(boot);
        return;
    };
    let mut rect = RECT::default();
    let hwnd = hwnd_of(handle);
    // SAFETY: Win32 境界。GetClientRect は hwnd と RECT への可変ポインタを要し、client 矩形を書き込むだけ。
    let got = unsafe { GetClientRect(hwnd, &mut rect) };
    assert!(
        got.as_bool(),
        "collision-probe: GetClientRect が失敗（hwnd={:?}）",
        hwnd
    );
    let client_w = (rect.right - rect.left) as u32;
    let client_h = (rect.bottom - rect.top) as u32;

    // emo 合成パイプラインと OS 窓パイプラインを経路独立に突き合わせる単位保存性検査。
    assert_eq!(
        (client_w, client_h),
        physical,
        "collision-probe: GetClientRect client 寸 {:?} が target_physical_size {:?} と不一致（k={}・native={}x{}・resize 要求寸 {:?}）— 本番 resize 経路の単位保存性違反（native 原寸への引き戻し・dpi/96 再スケール・論理 px 解釈の混入の疑い）",
        (client_w, client_h),
        physical,
        format_ratio(applied),
        native.0,
        native.1,
        boot.physical_size
    );
    tracing::info!(
        client_w,
        client_h,
        physical_w = physical.0,
        physical_h = physical.1,
        native_w = native.0,
        native_h = native.1,
        k = %format_ratio(applied),
        "collision-probe: ③ 物理寸整合 assert 通過（GetClientRect == target_physical_size）— 手動プロトコル ⑤ へ"
    );

    boot.phase = ProbePhase::Done;
    world.insert_non_send(boot);
    tracing::info!(
        "collision-probe: 自動 assert（③④）完了。マウスで頭/胸/背景を目視で狙い解決結果とペア列を記録してください（⑤）"
    );
}

/// ④ 描画一致の anchor: `read_back` した表示画素の Head/Bust 各矩形中心が不透明であることを hard assert する。
///
/// 当たり判定値（サーフェス px）の位置に実際に絵が描かれていることをマウス非依存で固定する。
/// 合成ビットマップ原点とサーフェス画像原点は一致し（`compute_extent` は原点 (0,0) 固定）、`read_back` が
/// 返すのは native 原寸の合成バイト列（拡大は GPU 変換の領分）なので、当たり判定値をそのまま画素 index へ写す。
///
/// # 証跡としての位置づけ
///
/// 「その位置に絵が描かれている」ことしか語らない描画証跡であり、当たり判定の証跡ではない。判定の証跡は
/// ⑤ の目視由来経路（`GetCursorPos`→`ScreenToClient`→`resolve_hit_region`）だけで、記録様式でも両者を
/// 別欄に分けて混ぜない（描画由来の点を判定へ注入すると自己整合の罠になる）。
fn assert_drawn_anchor(
    presenter: &EmoPresenter,
    target: TargetId,
    applied: ScaleRatio,
    native: (u32, u32),
) {
    let bytes = match presenter.read_back(target) {
        Ok(b) => b,
        Err(e) => panic!("collision-probe: read_back に失敗（④ 描画一致 anchor が取れない）: {e}"),
    };
    // 読み戻しは native 原寸なので長さは k に依らず `w*h*4`（伸びていたら拡大が漏れている）。
    let native_len = (native.0 as usize) * (native.1 as usize) * 4;
    assert_eq!(
        bytes.len(),
        native_len,
        "collision-probe: read_back バイト長 {} が native 原寸長 {native_len}（{}x{}×4）と不一致 — k={} の拡大が読み戻しへ漏れている",
        bytes.len(),
        native.0,
        native.1,
        format_ratio(applied)
    );
    for (rect, label) in [(HEAD_RECT, "Head"), (BUST_RECT, "Bust")] {
        let anchor = native_anchor(rect, label);
        assert_pixel_opaque(&bytes, native, anchor, label);
    }
    tracing::info!(
        k = %format_ratio(applied),
        "collision-probe: ④ 描画一致 anchor 通過（native 座標の Head/Bust 中心が不透明）— これは描画証跡であり判定証跡ではない（判定証跡は ⑤ の目視由来経路のみ）"
    );
}

/// 当たり判定矩形（サーフェス px）の中心を、そのまま anchor 画素として返す（当たり判定値と `read_back` は
/// 同じ native 座標系）。
///
/// anchor が矩形の内側に [`ANCHOR_MARGIN_PX`] 以上の余裕を持つことは hard assert する——退化した
/// （幅・高さが数 px の）矩形で、中心画素の不透明が縁にたまたま当たっただけになるのを防ぐ。
fn native_anchor((left, top, right, bottom): (i64, i64, i64, i64), label: &str) -> (u32, u32) {
    let anchor = (((left + right) / 2) as u32, ((top + bottom) / 2) as u32);
    let (l, t, r, b) = (left as u32, top as u32, right as u32, bottom as u32);
    assert!(
        anchor.0 >= l + ANCHOR_MARGIN_PX
            && anchor.0 + ANCHOR_MARGIN_PX <= r
            && anchor.1 >= t + ANCHOR_MARGIN_PX
            && anchor.1 + ANCHOR_MARGIN_PX <= b,
        "collision-probe: {label} anchor ({},{}) が矩形 ({l},{t})-({r},{b}) の内側 {ANCHOR_MARGIN_PX}px 余裕を満たさない（退化矩形＝中心の不透明が縁のたまたまになる）",
        anchor.0,
        anchor.1,
    );
    anchor
}

/// `read_back`（`stride = width*4`・BGRA・上端起点の密配列）の画素 `(px, py)` が不透明（α=0xFF）であることを
/// hard assert する。範囲外も落とす（バイト長は呼び手が確かめ済み）。
fn assert_pixel_opaque(bytes: &[u8], (w, h): (u32, u32), (px, py): (u32, u32), label: &str) {
    assert!(
        px < w && py < h,
        "collision-probe: {label} 中心 ({px},{py}) が合成外形 {w}×{h} の外（構図破綻＝collision 値と表示寸の乖離）"
    );
    // 画素 (px,py) の α は offset (py*w+px)*4 + 3。
    let idx = ((py * w + px) * 4 + 3) as usize;
    let alpha = bytes[idx];
    assert_eq!(
        alpha, 0xFF,
        "collision-probe: {label} 矩形中心 ({px},{py}) の画素が不透明でない（α={alpha}）— collision 値の位置に絵が描かれていない"
    );
}
