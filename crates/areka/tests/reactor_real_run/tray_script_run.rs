//! 本物の道で、台本の `\![set,tasktrayicon,…]` が通知領域のアイコンの絵と文言を差し替え・戻し・断り、切り替えで捨てられることを実機で確かめる走り。
//!
//! 根は増減の走り（親のファイル）と同じものに、emo2 の descript の `icon`（黄の `.ico`）と、試験で作った絵 5 つを足す。
//! 絵はどれも一色で、動く WebP だけが 1 コマ目の青と 2 コマ目の茶を持つ。emo2 で起こし、MCP の `sakurascript` で
//! 順に差し替えて戻し、最後に `icon` が赤い ANI の emo2ani へ切り替える。
//!
//! 絵は、インジケーターの中のアイコンを写し、その色の画素の囲みの寸法と中ほどで決める。文言は、マウスを重ねて
//! エクスプローラーが出したツールチップの字を UI オートメーションで読んで決め、読めなければ `unmeasured` にする。
//! アイコンの読み上げの名前は残すだけで、答えには使わない（エクスプローラーは、最初に登録された文言を前に付けたままにする）。
//! 答えの行の形は親の走りと同じで、`target\reactor-tray\script.txt` へ書く。
//! `not_met` か `unmeasured` が 1 つでもあれば最後に落とす。
//!
//! 先に要るもの（i686 の仲介）と隠れているインジケーターの開き方は、親のファイルの頭に書いたとおり。

use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use image::RgbImage;

use super::actions::{ACTIONS_LOG, LeftClick, z_order};
use super::restart::shell_pid;
use super::{
    ANI_NAME, CLEAR_FAILURES, ICON_REMOVED, ICON_UPDATED, Icons, OUT_DIR, SETTLE, SHOT_PAD, STEADY,
    STEADY_SECS, STEP_SECS, SWITCHED, TIP_APPROACH, TIP_STEP, TIP_TRIES, TIP_WAIT, UPSTREAM_UID,
    center, class_of, event_lines, ico_bytes, icon_rect, overflow, quoted, stage_root, uid_of,
    wait_event, with_icon,
};
use crate::bindings::{
    GetWindowThreadProcessId, HWND, IUIAutomationElement, IsWindowVisible, POINT, VK_ESCAPE,
};
use crate::common::{lines_with, mouse, per_monitor, wait_new};
use crate::desktop::{DESK, Records, gate_closed, park_cursor, tap, trial_point, windows_of};
use crate::menu_look::Reader;
use crate::probe::{close_window, spawn_other_window, verdict};
use crate::{FAILURES, field_u64};

#[path = "../../../areka-emo-atlas/examples/common/riff.rs"]
mod riff;

use riff::{
    WEBP_DISPOSE_BACKGROUND, WEBP_FLAG_ALPHA, WEBP_FLAG_ANIMATION, WEBP_NO_BLEND, encode_vp8l,
    riff_chunk, u24,
};

const SAFETY_EXIT: Duration = Duration::from_secs(420);
const DEADLINE: Duration = Duration::from_secs(480);

const APPLIED: &str = "event=\"tray_icon_script_applied\"";
const REFUSED: &str = "event=\"tray_icon_script_refused\"";
const DISCARDED: &str = "event=\"tray_icon_script_discarded\"";
const IMAGE_UNUSABLE: &str = "event=\"tray_icon_image_unusable\"";
/// emo2 のキャラクターとバルーンを隠す（インジケーターに重なって写しを隠すため）。
const HIDE: &str = r"\0\s[-1]\b[-1]\1\s[-1]\b[-1]\e";

const YELLOW: [u8; 3] = [255, 255, 0];
const GREEN: [u8; 3] = [0, 192, 0];
const MAGENTA: [u8; 3] = [255, 0, 255];
const CYAN: [u8; 3] = [0, 255, 255];
const BLUE: [u8; 3] = [0, 0, 255];
const BROWN: [u8; 3] = [128, 64, 0];
/// emo2ani の `icon` の 1 コマ目。
const RED: [u8; 3] = [255, 0, 0];
const COLOR_SLACK: u8 = 24;

const OWN: &str = "own.ico";
const ICO: &str = "green.ico";
const SQUARE: &str = "square.png";
const WIDE: &str = "wide.png";
const MOVING: &str = "moving.webp";
const BROKEN: &str = "broken.png";
/// 1 コマ目だけを短くする。動いていれば、写しのほとんどに 2 コマ目の色が出る。
const FRAME_MS: [u32; 2] = [200, 2_000];
const MOVING_SHOTS: usize = 4;
/// UI オートメーションのツールチップの部品の種類（`UIA_ToolTipControlTypeId`）。
const TOOLTIP_PART: i32 = 50022;
/// 通知領域のアイコンのツールチップを載せるエクスプローラーの窓のクラス。
const POPUP_CLASS: &str = "Xaml_WindowedPopupClass";
const TIP_LIMIT: usize = 127;

fn solid([r, g, b]: [u8; 3], w: u32, h: u32) -> Vec<u8> {
    [r, g, b, 255].repeat((w * h) as usize)
}

fn save_png(path: &Path, color: [u8; 3], w: u32, h: u32) {
    image::save_buffer(
        path,
        &solid(color, w, h),
        w,
        h,
        image::ExtendedColorType::Rgba8,
    )
    .unwrap_or_else(|e| panic!("{} を書けません: {e}", path.display()));
}

/// 一辺 64 の、コマごとに一色の動く WebP。
fn moving_webp(frames: [[u8; 3]; 2]) -> Vec<u8> {
    const SIDE: u32 = 64;
    let mut body = b"WEBP".to_vec();
    let mut vp8x = vec![WEBP_FLAG_ANIMATION | WEBP_FLAG_ALPHA, 0, 0, 0];
    vp8x.extend_from_slice(&u24(SIDE - 1).repeat(2));
    riff_chunk(&mut body, b"VP8X", &vp8x);
    riff_chunk(&mut body, b"ANIM", &[0; 6]);
    for (color, ms) in frames.into_iter().zip(FRAME_MS) {
        let mut anmf: Vec<u8> = [0, 0, SIDE - 1, SIDE - 1, ms]
            .into_iter()
            .flat_map(u24)
            .collect();
        anmf.push(WEBP_DISPOSE_BACKGROUND | WEBP_NO_BLEND);
        anmf.extend(encode_vp8l(
            &solid(color, SIDE, SIDE),
            SIDE,
            SIDE,
            image::ExtendedColorType::Rgba8,
        ));
        riff_chunk(&mut body, b"ANMF", &anmf);
    }
    let mut out = Vec::new();
    riff_chunk(&mut out, b"RIFF", &body);
    out
}

fn bgra([r, g, b]: [u8; 3]) -> [u8; 4] {
    [b, g, r, 255]
}

/// 差し替えの絵を `master` に置く。
fn write_pictures(master: &Path) {
    let write = |name: &str, bytes: &[u8]| {
        std::fs::write(master.join(name), bytes)
            .unwrap_or_else(|e| panic!("{name} を書けません: {e}"));
    };
    write(OWN, &ico_bytes(32, bgra(YELLOW)));
    write(ICO, &ico_bytes(32, bgra(GREEN)));
    save_png(&master.join(SQUARE), MAGENTA, 64, 64);
    save_png(&master.join(WIDE), CYAN, 96, 48);
    write(MOVING, &moving_webp([BLUE, BROWN]));
    write(BROKEN, b"\x89PNG\r\n\x1a\nthis is not a picture");
}

/// emo2 と emo2ani が自分から話し出さないようにする（写しの途中でキャラクターが出直すのを防ぐ）。
fn keep_quiet(master: &Path) {
    let path = master.join("pasta.toml");
    let text = std::fs::read_to_string(&path).expect("pasta.toml");
    let quiet = text
        .replace("talk_interval_min = 60", "talk_interval_min = 3600")
        .replace("talk_interval_max = 90", "talk_interval_max = 3600");
    assert_ne!(text, quiet, "検体の pasta.toml の話す間隔の行が変わった");
    std::fs::write(&path, quiet).unwrap();
}

/// 色の画素の囲み（左・上・右・下。右と下は含まない）と画素の数。
fn blob(img: &RgbImage, color: [u8; 3]) -> Option<([u32; 4], u32)> {
    img.enumerate_pixels()
        .filter(|(_, _, p)| {
            p.0.iter()
                .zip(color)
                .all(|(&a, b)| a.abs_diff(b) <= COLOR_SLACK)
        })
        .fold(None, |found, (x, y, _)| {
            let ([l, t, r, b], n) = found.unwrap_or(([x, y, x + 1, y + 1], 0));
            Some(([l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)], n + 1))
        })
}

fn middle([l, t, r, b]: [u32; 4]) -> [u32; 2] {
    [l + r, t + b]
}

/// 写しの中の絵が `color` の `w`×`h` で、中ほどが `centre`（2 倍の座標）に合うか。外れなら理由。
fn picture_fault(
    img: &RgbImage,
    color: [u8; 3],
    (w, h): (u32, u32),
    centre: Option<[u32; 2]>,
) -> Option<String> {
    let Some((area, count)) = blob(img, color) else {
        return Some("color_not_found".into());
    };
    let (aw, ah) = (area[2] - area[0], area[3] - area[1]);
    if aw.abs_diff(w) > 2 || ah.abs_diff(h) > 2 {
        return Some(format!("size={aw}x{ah} wanted={w}x{h}"));
    }
    if count * 10 < aw * ah * 9 {
        return Some(format!("filled={count} of {aw}x{ah}"));
    }
    let at = middle(area);
    centre
        .filter(|c| c[0].abs_diff(at[0]) > 2 || c[1].abs_diff(at[1]) > 2)
        .map(|c| format!("centre_x2={at:?} wanted={c:?}"))
}

/// Windows の受け付ける長さに収めた文言（ここで使う文言は 1 字が 1 単位）。
fn shown_tip(text: &str) -> String {
    if text.chars().count() <= TIP_LIMIT {
        return text.to_owned();
    }
    text.chars()
        .take(TIP_LIMIT - 1)
        .chain(std::iter::once('…'))
        .collect()
}

/// マウスを重ねてから出た、子のほかの窓 1 つ。
#[derive(Debug)]
struct Popup {
    class: String,
    /// エクスプローラーの窓か。
    shell: bool,
    /// 名の在る部品の種類と名。
    parts: Vec<(i32, String)>,
}

/// 文言の答え。エクスプローラーが出したツールチップの字だけで決め、読めなければ測れなかったことにする。
fn tip_answer(popups: &[Popup], want: &str) -> &'static str {
    let mut texts = popups
        .iter()
        .filter(|p| p.shell && p.class == POPUP_CLASS)
        .flat_map(|p| &p.parts)
        .filter(|(kind, _)| *kind == TOOLTIP_PART)
        .map(|(_, text)| text.as_str())
        .peekable();
    if texts.peek().is_none() {
        return "unmeasured(no_tooltip)";
    }
    verdict(texts.all(|text| text == want))
}

fn owner_of(h: isize) -> u32 {
    let mut pid = 0u32;
    // SAFETY: pid はローカルの u32 で、そこへ書くだけ。窓が無効なら 0 を返すだけ。
    unsafe { GetWindowThreadProcessId(h as HWND, &mut pid) };
    pid
}

fn name_of(element: &IUIAutomationElement) -> Option<String> {
    // SAFETY: a property read on a live element; an element that is gone answers with an error.
    let name = unsafe { element.CurrentName() }.ok()?;
    let name = String::from_utf16_lossy(&name);
    (!name.trim().is_empty()).then_some(name)
}

impl Reader {
    fn name_at(&self, x: i32, y: i32) -> Option<String> {
        // SAFETY: POINT is passed by value; a point with nothing to read answers with an error.
        name_of(&unsafe { self.client.ElementFromPoint(POINT { x, y }) }.ok()?)
    }

    /// アイコンの矩形の中の点から読んだ名（絵の上では名の無い部品に当たるので、点をずらして読む）。
    fn icon_name(&self, r: [i32; 4]) -> Option<String> {
        let (w, h) = (r[2] - r[0], r[3] - r[1]);
        (1..8)
            .flat_map(|j| (1..8).map(move |i| (i, j)))
            .find_map(|(i, j)| self.name_at(r[0] + w * i / 8, r[1] + h * j / 8))
    }

    /// 窓の中の、名の在る部品の種類と名。
    fn parts(&self, h: isize) -> Vec<(i32, String)> {
        let mut out = Vec::new();
        // SAFETY: a dead window only makes the call fail.
        if let Ok(root) = unsafe { self.client.ElementFromHandle((h as HWND).cast()) } {
            self.walk(&root, &mut out);
        }
        out
    }

    fn walk(&self, element: &IUIAutomationElement, out: &mut Vec<(i32, String)>) {
        // SAFETY: a property read on a live element; an element that is gone answers with an error.
        let kind = unsafe { element.CurrentControlType() }.unwrap_or_default();
        out.extend(name_of(element).map(|name| (kind, name)));
        // SAFETY: tree reads on live elements; the end of the list comes back as an error.
        let mut next = unsafe { self.walker.GetFirstChildElement(element) };
        while let Ok(child) = next {
            self.walk(&child, out);
            // SAFETY: as above.
            next = unsafe { self.walker.GetNextSiblingElement(&child) };
        }
    }
}

/// 子のほかの、見えている最上位の窓。
fn shown_outside(pid: u32) -> Vec<isize> {
    let own: Vec<isize> = windows_of(pid).iter().map(|w| w.h as isize).collect();
    z_order()
        .into_iter()
        // SAFETY: 値だけを返す照会。
        .filter(|&h| !own.contains(&h) && unsafe { IsWindowVisible(h as HWND) }.as_bool())
        .collect()
}

/// 差し替えの走り 1 回。
struct Script {
    t: Icons,
    reader: Reader,
    uid: u32,
    ghost: String,
    side: u32,
    /// emo2 の `ghost\master`（差し替えの絵の置き場）。
    master: PathBuf,
    work: [i32; 4],
    /// 起動の絵の中ほど（2 倍の座標）。ほかの絵もここに合うはず。
    centre: Option<[u32; 2]>,
}

/// 台本を送った結果の、新しい記録の行。
struct Sent {
    script: Option<String>,
    updated: Option<String>,
}

impl Script {
    /// 根と差し替えの絵を `target\reactor-tray\<name>-root` に置き、emo2 で起こす。
    fn start(name: &'static str, safety_exit: Duration, deadline: Duration) -> Script {
        per_monitor();
        let (_, work) = trial_point();
        let (root, emo2, _) = stage_root(&format!("{name}-root"));
        let master = root.join(r"ghost\emo2\ghost\master");
        let descript = master.join("descript.txt");
        let text = std::fs::read_to_string(&descript).expect("emo2 の descript.txt（UTF-8）");
        std::fs::write(&descript, with_icon(&text, &emo2, OWN)).unwrap();
        write_pictures(&master);
        keep_quiet(&master);
        keep_quiet(&root.join(r"ghost\emo2ani\ghost\master"));
        let other_rect = [work[0] + 40, work[1] + 40, work[0] + 400, work[1] + 260];
        // Outside clicks and stray keys land on this window, not on the developer's applications.
        let other = spawn_other_window(other_rect);
        park_cursor(work);
        let (t, first, _) = Icons::start_for(
            &root,
            ACTIONS_LOG,
            Records::new(OUT_DIR, name),
            other,
            other_rect,
            safety_exit,
            deadline,
        );
        Script {
            uid: uid_of(&first).unwrap_or_else(|| panic!("番号が無い: {first}")),
            side: field_u64(&first, " size").unwrap_or_else(|| panic!("寸法が無い: {first}"))
                as u32,
            ghost: emo2,
            reader: Reader::new(),
            t,
            master,
            work,
            centre: None,
        }
    }

    /// 子を閉じ、終わり方を残す。子の記録の全部を返す。
    fn end(&mut self) -> String {
        let ended = self.t.run.close();
        let all = self.t.run.output();
        let left = self.t.present(&[self.uid, UPSTREAM_UID]);
        let removed = event_lines(&self.t.run, ICON_REMOVED, &format!(" uid={} ", self.uid)).len();
        let failures: Vec<&str> = FAILURES
            .iter()
            .chain(&CLEAR_FAILURES)
            .filter(|f| all.contains(**f))
            .copied()
            .collect();
        self.t.note(format!(
            "ending exit={:?} by={:?} removed={removed} failures={failures:?} present={left:?} answer={}",
            ended.status.code(),
            ended.by,
            verdict(
                ended.status.code() == Some(0)
                    && removed == 1
                    && failures.is_empty()
                    && left.iter().all(|(_, r)| r.is_none())
            )
        ));
        self.t.rec.save("child.log", &all);
        close_window(self.t.other);
        all
    }

    /// 外れた点か測れなかった点が在れば落とす。
    fn judge(&self) {
        let unmeasured = self.t.rec.unmeasured();
        assert!(
            self.t.not_met.is_empty() && unmeasured.is_empty(),
            "外れた点: {:#?}\n測れなかった点: {unmeasured:#?}\n答えは target\\{OUT_DIR} の下",
            self.t.not_met
        );
    }

    /// インジケーターを開いてアイコンを写す。
    fn shoot(&mut self, name: &str) -> Result<RgbImage, String> {
        if !self.t.reveal(name, self.uid) {
            return Err("icon_not_reachable".into());
        }
        let r = icon_rect(self.t.receiver, self.uid).ok_or("no_rect")?;
        let path = self.t.rec.shot(
            name,
            [
                r[0] - SHOT_PAD,
                r[1] - SHOT_PAD,
                r[2] + SHOT_PAD,
                r[3] + SHOT_PAD,
            ],
        )?;
        image::open(&path)
            .map(|i| i.to_rgb8())
            .map_err(|e| e.to_string())
    }

    fn close_overflow(&self) {
        if overflow().is_some() {
            tap(VK_ESCAPE);
            sleep(SETTLE);
        }
    }

    /// 今のアイコンが `color` の `size` の絵か。写しが合うまで数回写す。
    fn picture(&mut self, label: &str, color: [u8; 3], size: (u32, u32)) {
        let mut faults = Vec::new();
        let mut area = None;
        for i in 0..TIP_TRIES {
            let fault = match self.shoot(&format!("{label}-picture-{i}")) {
                Ok(img) => {
                    area = blob(&img, color);
                    picture_fault(&img, color, size, self.centre)
                }
                Err(why) => Some(why),
            };
            self.close_overflow();
            match fault {
                Some(fault) => faults.push(fault),
                None => {
                    self.centre = self.centre.or(area.map(|(a, _)| middle(a)));
                    faults.clear();
                    break;
                }
            }
        }
        self.t.note(format!(
            "{label}_picture color={color:?} wanted={size:?} found={area:?} faults={faults:?} answer={}",
            verdict(faults.is_empty())
        ));
    }

    /// 続けて写した全部が 1 コマ目の色だけで、`other` の色の画素が無いか。
    fn stands_still(&mut self, label: &str, color: [u8; 3], other: [u8; 3]) {
        let mut seen = Vec::new();
        for i in 0..MOVING_SHOTS {
            let shot = self.shoot(&format!("{label}-still-{i}"));
            seen.push(shot.map(|img| {
                let count = |c| blob(&img, c).map_or(0, |(_, n)| n);
                (count(color), count(other))
            }));
        }
        self.close_overflow();
        let whole = self.side * self.side * 9 / 10;
        let ok = seen
            .iter()
            .all(|s| matches!(s, Ok((first, 0)) if *first >= whole));
        self.t.note(format!(
            "{label}_still first_and_second_pixels={seen:?} answer={}",
            verdict(ok)
        ));
    }

    /// アイコンの文言が `want` か。
    fn tip(&mut self, label: &str, want: &str) {
        let pid = self.t.run.pid();
        let shell = shell_pid();
        let mut seen = String::new();
        let mut answer = "unmeasured(icon_not_reachable)";
        for i in 0..TIP_TRIES {
            let Some(r) = self
                .t
                .reveal(label, self.uid)
                .then(|| icon_rect(self.t.receiver, self.uid))
                .flatten()
            else {
                continue;
            };
            let name = self.reader.icon_name(r);
            let before = shown_outside(pid);
            let (x, y) = center(r);
            for d in TIP_APPROACH {
                mouse(0, x - d, y);
                sleep(TIP_STEP);
            }
            sleep(TIP_WAIT);
            let popups: Vec<Popup> = shown_outside(pid)
                .into_iter()
                .filter(|h| !before.contains(h))
                .map(|h| Popup {
                    class: class_of(h),
                    shell: Some(owner_of(h)) == shell,
                    parts: self.reader.parts(h),
                })
                .collect();
            let shot = self.t.tip_around(&format!("{label}-tip-{i}"), (x, y));
            park_cursor(self.work);
            self.close_overflow();
            answer = tip_answer(&popups, want);
            seen = format!("accessible_name={name:?} popups={popups:?} file={shot:?}");
            if answer == "met" {
                break;
            }
            self.t
                .rec
                .add(format!("# {label}_tip try={i} {seen} got={answer}"));
        }
        self.t.note(format!(
            "{label}_tip wanted={want:?} {seen} answer={answer}"
        ));
    }

    /// 台本を流し、`event` の行とアイコンの書き直しの行を待つ。
    fn send(&mut self, script: &str, event: &str) -> Sent {
        let before = lines_with(&self.t.run, event).len();
        let updates = lines_with(&self.t.run, ICON_UPDATED).len();
        let ghost = self.ghost.clone();
        self.t.send(&ghost, script);
        let script = wait_new(&self.t.run, event, before, STEP_SECS);
        // The notification area is written on another thread; a refusal must leave it alone.
        sleep(SETTLE);
        Sent {
            script,
            updated: event_lines(&self.t.run, ICON_UPDATED, "")
                .into_iter()
                .nth(updates),
        }
    }

    /// 差し替えか取り消しの台本を流し、当たった記録と書き直しの記録を見る。
    fn apply(&mut self, label: &str, args: &str, file: &str, picture: &str, text: &str) {
        let sent = self.send(&format!(r"\![set,tasktrayicon,{args}]\e"), APPLIED);
        let ok = sent.script.as_deref().is_some_and(|l| {
            quoted(l, "picture") == Some(picture)
                && quoted(l, "text") == Some(text)
                && quoted(l, "ghost") == Some(&self.ghost)
                && quoted(l, "file")
                    .is_some_and(|f| f.ends_with(file) && file.is_empty() == f.is_empty())
        }) && sent
            .updated
            .as_deref()
            .is_some_and(|l| uid_of(l) == Some(self.uid) && quoted(l, "picture") == Some("ghost"));
        self.t.note(format!(
            "{label}_record applied={:?} updated={:?} answer={}",
            sent.script,
            sent.updated,
            verdict(ok)
        ));
    }

    /// 右クリックのメニューと左クリックを行い、手前に出たゴーストの窓を返す。
    fn clicks(&mut self, label: &str) -> Vec<isize> {
        let (uid, ghost, work) = (self.uid, self.ghost.clone(), self.work);
        self.t
            .menu_from_icon(&format!("{label}_menu"), &ghost, work, |t| {
                t.press_icon(label, uid, true).then(Instant::now)
            });
        let Some(LeftClick {
            clicked,
            before,
            mut raised,
            total,
        }) = self.t.left_click(label, uid)
        else {
            self.t
                .note(format!("{label}_raise answer=unmeasured(icon_not_reached)"));
            return Vec::new();
        };
        self.t.note(format!(
            "{label}_raise clicked={clicked:?} before_in_front={before} raised={} ghost_windows={total} answer={}",
            raised.len(),
            verdict(
                clicked.as_ref() == Some(&ghost)
                    && before == 0
                    && total > 0
                    && raised.len() == total
            )
        ));
        raised.sort_unstable();
        park_cursor(self.work);
        raised
    }
}

#[test]
#[ignore = "GUI: 本物の areka とゴーストの窓を出し、通知領域をマウスで押す"]
fn gui_a_script_replaces_and_restores_the_tray_icon_until_the_ghost_is_switched() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = Script::start("script", SAFETY_EXIT, DEADLINE);
    let emo2 = s.ghost.clone();
    let whole = (s.side, s.side);
    let own_tip = format!("areka/{emo2}");

    // ---- 差し替えの前 ----
    s.picture("before", YELLOW, whole);
    s.tip("before", &own_tip);
    let raised_before = s.clicks("before");

    // ---- .ico と文言・クリックの働き ----
    let ico_tip = "知らせが 1 件 & 未読";
    s.apply(
        "ico",
        &format!("{ICO},{ico_tip}"),
        ICO,
        "replaced",
        "replaced",
    );
    s.picture("ico", GREEN, whole);
    s.tip("ico", ico_tip);
    let raised = s.clicks("replaced");
    s.t.note(format!(
        "replaced_raises_the_same_windows before={} replaced={} answer={}",
        raised_before.len(),
        raised.len(),
        verdict(!raised.is_empty() && raised == raised_before)
    ));
    s.t.send(&emo2, HIDE);
    sleep(SETTLE);

    // ---- PNG と文言 ----
    let png_tip = "四角の PNG";
    s.apply(
        "png",
        &format!("{SQUARE},{png_tip}"),
        SQUARE,
        "replaced",
        "replaced",
    );
    s.picture("png", MAGENTA, whole);
    s.tip("png", png_tip);

    // ---- 壊れた PNG: 前の絵と文言が残る ----
    let sent = s.send(
        &format!(r"\![set,tasktrayicon,{BROKEN},出てはいけない文言]\e"),
        REFUSED,
    );
    s.t.note(format!(
        "broken_record refused={:?} updated={:?} answer={}",
        sent.script,
        sent.updated,
        verdict(
            sent.updated.is_none()
                && sent.script.as_deref().is_some_and(|l| {
                    quoted(l, "ghost") == Some(&emo2)
                        && l.contains(BROKEN)
                        && quoted(l, "reason").is_some_and(|r| r.starts_with("unreadable: "))
                })
        )
    ));
    s.picture("broken", MAGENTA, whole);
    s.tip("broken", png_tip);

    // ---- 正方形でない PNG（文言は省く） ----
    s.apply("wide", WIDE, WIDE, "replaced", "kept");
    s.picture("wide", CYAN, (s.side, s.side / 2));
    s.tip("wide", png_tip);

    // ---- 空のファイル名: 絵だけが戻る ----
    s.apply("empty", "", "", "restored", "kept");
    s.picture("empty", YELLOW, whole);
    s.tip("empty", png_tip);

    // ---- 動く画像は 1 コマ目のまま・長い文言は末尾を省く ----
    let long = "0123456789".repeat(20);
    s.apply(
        "moving",
        &format!("{MOVING},{long}"),
        MOVING,
        "replaced",
        "replaced",
    );
    s.picture("moving", BLUE, whole);
    s.stands_still("moving", BLUE, BROWN);
    s.tip("long", &shown_tip(&long));

    // ---- --reset: 絵も文言も戻る ----
    s.apply("reset", "--reset", "", "restored", "restored");
    s.picture("reset", YELLOW, whole);
    s.tip("reset", &own_tip);

    // ---- 差し替えたまま切り替える: 次のゴーストの絵と文言になる ----
    s.apply(
        "again",
        &format!("{ICO},{ico_tip}"),
        ICO,
        "replaced",
        "replaced",
    );
    s.picture("again", GREEN, whole);
    let switched = lines_with(&s.t.run, SWITCHED).len();
    let steady = lines_with(&s.t.run, STEADY).len();
    s.t.send(&emo2, &format!(r"\0\![change,ghost,{ANI_NAME}]\e"));
    let done = wait_new(&s.t.run, SWITCHED, switched, STEP_SECS).is_some();
    let updated = wait_event(&s.t.run, ICON_UPDATED, &format!("ghost=\"{ANI_NAME}\""), 0);
    let discarded = lines_with(&s.t.run, DISCARDED);
    s.t.note(format!(
        "switch_record done={done} discarded={discarded:?} updated={updated:?} answer={}",
        verdict(
            done && updated.as_deref().and_then(uid_of) == Some(s.uid)
                && discarded.len() == 1
                && quoted(&discarded[0], "ghost") == Some(&emo2)
                && quoted(&discarded[0], "reason") == Some("ghost_replaced")
        )
    ));
    s.ghost = ANI_NAME.to_owned();
    let _ = wait_new(&s.t.run, STEADY, steady, STEADY_SECS);
    s.t.send(ANI_NAME, HIDE);
    sleep(SETTLE);
    s.picture("switch", RED, whole);
    s.tip("switch", &format!("areka/{ANI_NAME}"));

    // ---- 終わり ----
    let all = s.end();
    let unusable = all.lines().filter(|l| l.contains(IMAGE_UNUSABLE)).count();
    s.t.note(format!(
        "checked_pictures_all_shown image_unusable={unusable} answer={}",
        verdict(unusable == 0)
    ));
    s.judge();
}

#[path = "tray_script_return_run.rs"]
mod return_run;

#[cfg(test)]
#[path = "tray_script_run_tests.rs"]
mod tests;
