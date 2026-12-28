//! キャラクターの右クリックメニューを開き、行を指してサムネイルを出し、Esc で閉じる。

use std::thread::sleep;
use std::time::Duration;

use crate::OPEN_FOR;
use crate::bindings::{MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, VK_DOWN, VK_ESCAPE, VK_RIGHT};
use crate::child::{WAIT, wait_until};
use crate::common::{lines_with, mouse, wait_new};
use crate::desktop::{
    Child, HOST_CLASS, Records, Win, field_text, foreground, hit_point, tap, thread_of, windows_of,
};
use crate::picture;

const OPENED: &str = "event=\"reactor_part_opened\"";
const CLOSED: &str = "event=\"reactor_part_closed\"";
const THUMBNAIL: &str = "event=\"menu_thumbnail_shown\"";
const FOCUSED: &str = "signal=GotFocus";
const ENTERED: &str = "signal=PointerEntered";
/// 開いた段の窓は、出た直後に置き直される。
const SETTLE: Duration = Duration::from_millis(300);
/// 見出しに着くまでに押す下の矢印の上限。
const DOWN_TRIES: usize = 9;
/// 根のメニューの高さを割る数（1 行に 4 点ほど乗る）。
const SCAN_DIVISIONS: i32 = 80;
const SCAN_GAP: Duration = Duration::from_millis(60);
const GLIDE_STEPS: i32 = 10;
const GLIDE_GAP: Duration = Duration::from_millis(10);

/// サムネイルの出る行の指し方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Keys,
    Mouse,
}

/// メニューの開閉のくり返しが覚えておくこと。
#[derive(Default)]
pub struct ThumbnailMenu {
    way: Option<Way>,
    /// 見出しの行の、根のメニューの上端からの高さ。
    heading: Option<i32>,
}

/// 土台のスレッド。
pub fn reactor_thread(pid: u32) -> Result<u32, String> {
    windows_of(pid)
        .into_iter()
        .find(|w| w.class == HOST_CLASS)
        .map(|w| w.tid)
        .ok_or_else(|| format!("no {HOST_CLASS} window; the WinUI menu cannot open"))
}

impl ThumbnailMenu {
    /// 1 回開いて、サムネイルを出して、閉じる。
    pub fn reopen(&mut self, child: &Child, rec: &mut Records, round: usize) -> Result<(), String> {
        let known = self.way;
        let way = pick_way(known, |way| self.show_once(child, way, rec, round))?;
        if known.is_none() {
            rec.add(format!("way to the thumbnail: {way:?}"));
            self.way = Some(way);
        }
        Ok(())
    }

    /// `way` でサムネイルが出たかを返す。出なくても、メニューは閉じる。
    fn show_once(
        &mut self,
        child: &Child,
        way: Way,
        rec: &mut Records,
        round: usize,
    ) -> Result<bool, String> {
        let (closed, thumbnails) = (count(child, CLOSED), count(child, THUMBNAIL));
        open(child)?;
        let missed = match way {
            Way::Keys => by_keys(child)?,
            Way::Mouse => self.by_mouse(child)?,
        };
        let missed = missed.or_else(|| {
            wait_new(&child.run, THUMBNAIL, thumbnails, WAIT.as_secs())
                .is_none()
                .then(|| format!("no new record {THUMBNAIL} in {} s", WAIT.as_secs()))
        });
        match &missed {
            Some(reason) => rec.add(format!("round {round}: {way:?} showed nothing: {reason}")),
            None => sleep(OPEN_FOR),
        }
        if round == 1 {
            let mut windows = child.menus();
            windows.extend(child.others());
            if let Some(rect) = around(&windows) {
                picture(rec, "open", rect);
            }
        }
        close(child, closed)?;
        Ok(missed.is_none())
    }

    /// 見出しの行に乗せて子の段を開き、その行へ滑らせる。検体のシェルは 1 つなので、段の中ほどが行になる。
    /// 行に着けなければ理由を返す。
    fn by_mouse(&mut self, child: &Child) -> Result<Option<String>, String> {
        let root = in_front(child)?.remove(0);
        let [left, top, right, _] = root.rect;
        let x = left + (right - left) / 4;
        if self.heading.is_none() {
            self.heading = find_heading(child, root.rect, x);
        }
        let Some(heading) = self.heading else {
            return Ok(Some("the mouse met no submenu row".into()));
        };
        let y = top + heading;
        mouse(0, x, y);
        let submenu = || child.menus().into_iter().find(|w| w.h != root.h);
        if let Err(reason) = wait_until("opening the submenu", || Ok(submenu())) {
            return Ok(Some(reason));
        }
        sleep(SETTLE);
        let Some(Win { rect, .. }) = submenu() else {
            return Ok(Some("the submenu closed by itself".into()));
        };
        let (to_x, to_y) = ((rect[0] + rect[2]) / 2, (rect[1] + rect[3]) / 2);
        // 子の段へ一気に飛ぶと、見出しから離れたとみなされて段が閉じることがある。
        for step in 1..=GLIDE_STEPS {
            mouse(0, x + (to_x - x) * step / GLIDE_STEPS, y);
            sleep(GLIDE_GAP);
        }
        mouse(0, to_x, to_y);
        Ok(None)
    }
}

/// 覚えた指し方だけを使う。まだ無ければ、キー、マウスの順に試し、サムネイルの出た方を返す。
///
/// `show` が失敗（メニューが開かない・閉じないなど）を返したら、もう一方は試さない。
fn pick_way(
    known: Option<Way>,
    mut show: impl FnMut(Way) -> Result<bool, String>,
) -> Result<Way, String> {
    let ways = known.map_or(vec![Way::Keys, Way::Mouse], |way| vec![way]);
    for way in &ways {
        if show(*way)? {
            return Ok(*way);
        }
    }
    Err(format!("no thumbnail (tried {ways:?})"))
}

fn count(child: &Child, needle: &str) -> usize {
    lines_with(&child.run, needle).len()
}

fn open(child: &Child) -> Result<(), String> {
    if !child.menus().is_empty() {
        return Err("a menu is already open".into());
    }
    if child.others().iter().all(|w| w.owned) {
        return Err("no character window".into());
    }
    let character = child.character();
    let (x, y) = hit_point(character.h, character.rect)
        .ok_or("no point of the character takes the mouse")?;
    let opened = count(child, OPENED);
    if mouse(MOUSEEVENTF_RIGHTDOWN, x, y) + mouse(MOUSEEVENTF_RIGHTUP, x, y) != 2 {
        return Err("the right click was not sent".into());
    }
    wait_new(&child.run, OPENED, opened, WAIT.as_secs()).ok_or_else(|| {
        format!(
            "no record {OPENED} in {} s after a right click at {x},{y}",
            WAIT.as_secs()
        )
    })?;
    sleep(SETTLE);
    Ok(())
}

/// 出ているメニューの段。無いか、前面がメニューのスレッドの窓でなければ、入力の届く先が違うので失敗にする。
fn in_front(child: &Child) -> Result<Vec<Win>, String> {
    let menus = child.menus();
    if menus.is_empty() {
        return Err("the menu closed by itself".into());
    }
    if Some(thread_of(foreground())) != child.reactor_tid {
        return Err("another window is in front of the menu".into());
    }
    Ok(menus)
}

fn menu_key(child: &Child, vk: i32) -> Result<(), String> {
    in_front(child)?;
    tap(vk);
    Ok(())
}

/// 下の矢印で最初の開ける見出しへ動き、右の矢印で子の段の 1 行目へ入る。見出しに着けなければ理由を返す。
fn by_keys(child: &Child) -> Result<Option<String>, String> {
    for _ in 0..DOWN_TRIES {
        let focused = count(child, FOCUSED);
        menu_key(child, VK_DOWN)?;
        let moved = wait_new(&child.run, FOCUSED, focused, 1).is_some();
        // 開いたときの選択の合図が遅れて混ざっても、今の行は最後の合図で分かる。
        let now = lines_with(&child.run, FOCUSED).pop();
        if moved && now.is_some_and(|line| is_heading(&line)) {
            menu_key(child, VK_RIGHT)?;
            return Ok(None);
        }
    }
    Ok(Some(format!(
        "no submenu row took the focus in {DOWN_TRIES} presses of Down"
    )))
}

/// 行の合図の記録が、子の段を持つ見出しの物か。
fn is_heading(signal: &str) -> bool {
    field_text(signal, "item") == Some("None")
}

/// 上からなぞり、最初に合図の来た見出しの、根のメニューの上端からの高さを返す。使えない見出しは合図を出さない。
fn find_heading(child: &Child, [_, top, _, bottom]: [i32; 4], x: i32) -> Option<i32> {
    let step = ((bottom - top) / SCAN_DIVISIONS).max(1);
    let mut met = count(child, ENTERED);
    for y in (top + step..bottom).step_by(step as usize) {
        mouse(0, x, y);
        sleep(SCAN_GAP);
        let entered = lines_with(&child.run, ENTERED);
        if entered[met..].iter().any(|line| is_heading(line)) {
            return Some(y + step - top);
        }
        met = entered.len();
    }
    None
}

/// 段を 1 つずつ Esc で閉じ、何も選ばずに終わったことを確かめる。
fn close(child: &Child, closed_before: usize) -> Result<(), String> {
    let closed = || count(child, CLOSED) > closed_before;
    while !closed() {
        let levels = in_front(child)?.len();
        tap(VK_ESCAPE);
        wait_until("closing a menu level with Esc", || {
            Ok((closed() || child.menus().len() < levels).then_some(()))
        })?;
        if child.menus().is_empty() {
            break;
        }
    }
    let line = wait_new(&child.run, CLOSED, closed_before, WAIT.as_secs())
        .ok_or_else(|| format!("no record {CLOSED} in {} s", WAIT.as_secs()))?;
    if field_text(&line, "outcome") != Some("Dismissed") {
        return Err("a menu item was chosen".into());
    }
    wait_until("hiding the menu", || {
        Ok(child.menus().is_empty().then_some(()))
    })
}

/// 窓を全部囲む矩形。
fn around(windows: &[Win]) -> Option<[i32; 4]> {
    windows.iter().map(|w| w.rect).reduce(|a, b| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    })
}

/// `works` の指し方でだけサムネイルが出るときの、選んだ指し方と試した順。
fn pick(known: Option<Way>, works: &[Way]) -> (Result<Way, String>, Vec<Way>) {
    let mut tried = Vec::new();
    let picked = pick_way(known, |way| {
        tried.push(way);
        Ok(works.contains(&way))
    });
    (picked, tried)
}

#[test]
fn the_mouse_is_used_only_when_the_keys_show_no_thumbnail() {
    use Way::{Keys, Mouse};
    assert_eq!(pick(None, &[Keys, Mouse]), (Ok(Keys), vec![Keys]));
    assert_eq!(pick(None, &[Mouse]), (Ok(Mouse), vec![Keys, Mouse]));
    let (none, tried) = pick(None, &[]);
    assert!(none.is_err());
    assert_eq!(tried, [Keys, Mouse]);
}

#[test]
fn a_way_once_picked_is_never_changed() {
    use Way::{Keys, Mouse};
    for (known, other) in [(Keys, Mouse), (Mouse, Keys)] {
        assert_eq!(pick(Some(known), &[known]), (Ok(known), vec![known]));
        let (picked, tried) = pick(Some(known), &[other]);
        assert!(picked.is_err());
        assert_eq!(tried, [known]);
    }
}

#[test]
fn a_menu_that_does_not_open_or_close_stops_the_run_without_the_other_way() {
    let mut tried = 0;
    let picked = pick_way(None, |_| {
        tried += 1;
        Err("stuck".into())
    });
    assert_eq!((picked, tried), (Err("stuck".into()), 1));
}

#[test]
fn a_row_signal_tells_a_heading_from_an_item() {
    let signal = |item: &str| {
        format!(
            "DEBUG areka_reactor::reactor_thread::menu: [menu::on_pointed] menu row event \
             event=\"menu_pointed_signal\" ticket=1 row=3 item={item} signal=GotFocus \
             changed=true focus_state=Keyboard"
        )
    };
    assert!(is_heading(&signal("None")));
    assert!(!is_heading(&signal("Some(ItemId(3))")));
}
