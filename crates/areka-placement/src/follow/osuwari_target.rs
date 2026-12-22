//! お座りの相手にしてよい窓の見分け（座れない理由・シェルの窓・自分に戻る相手）。

use std::collections::{HashMap, HashSet};

use wintf::ecs::window::{WindowFacts, WindowId, WindowView};

use super::super::seat::GhostSeatId;
use super::RectPx;

/// デスクトップ・タスクビュー・スタート・検索・入力パネルの窓の（クラス名・実行ファイルの名）。
///
/// 同じクラス名をふつうのアプリの窓も使うので、組で見分ける。タスクバーは座れる窓なので入れない。
pub(super) const SHELL_CLASSES: &[(&str, &str)] = &[
    ("Progman", "explorer.exe"),
    ("WorkerW", "explorer.exe"),
    ("ForegroundStaging", "explorer.exe"),
    ("XamlExplorerHostIslandWindow", "explorer.exe"),
    ("ApplicationFrameWindow", "explorer.exe"),
    ("Windows.UI.Core.CoreWindow", "SearchHost.exe"),
    ("Windows.UI.Core.CoreWindow", "explorer.exe"),
    ("Windows.UI.Core.CoreWindow", "TextInputHost.exe"),
    ("Windows.UI.Core.CoreWindow", "ShellHost.exe"),
    ("Windows.UI.Core.CoreWindow", "StartMenuExperienceHost.exe"),
    ("Windows.UI.Core.CoreWindow", "ShellExperienceHost.exe"),
];

/// お座りの相手の窓（番号と見た目の枠）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeatTarget {
    pub id: WindowId,
    pub frame: RectPx,
}

/// 座れない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsittable {
    /// 窓がもう無い。
    Missing,
    Minimized,
    Hidden,
    /// 隠れている（別の仮想デスクトップの窓を含む）。
    Cloaked,
    Owned,
    OwnProcess,
    Shell,
    /// 座る相手をたどると、座ろうとしている窓に戻る。
    LoopsBack,
    FrameUnreadable,
}

/// キャラクターの窓 1 つ（席とスコープ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SeatScope {
    pub seat: GhostSeatId,
    pub scope: u32,
}

#[derive(Debug, Clone, Copy)]
enum Link {
    Target(WindowId),
    Parent(SeatScope),
}

/// どの窓がどのキャラクターのものか（バルーンはそのキャラクター）と、そのキャラクターの位置が次に何で決まるか。
#[derive(Debug, Clone, Default)]
pub struct SeatLinks {
    owners: HashMap<WindowId, SeatScope>,
    next: HashMap<SeatScope, Link>,
}

impl SeatLinks {
    /// キャラクターの窓かバルーンの窓を、そのキャラクターのものにする。
    pub fn own(&mut self, window: WindowId, owner: SeatScope) {
        self.owners.insert(window, owner);
    }

    /// キャラクターの今の相手を置き換える（`None` は相手なし）。
    pub fn sit(&mut self, sitter: SeatScope, target: Option<WindowId>) {
        match target {
            Some(target) => self.next.insert(sitter, Link::Target(target)),
            None => self.next.remove(&sitter),
        };
    }

    /// 窓の組の子を、組の親につなぐ。
    pub fn follow(&mut self, child: SeatScope, parent: SeatScope) {
        self.next.insert(child, Link::Parent(parent));
    }

    /// 窓の持ち主から相手と組の親をたどると `me` に着くか。`me` を通らない輪でも終わる。
    fn leads_back(&self, window: WindowId, me: SeatScope) -> bool {
        let mut passed = HashSet::new();
        let mut at = self.owners.get(&window).copied();
        while let Some(scope) = at {
            if scope == me {
                return true;
            }
            if !passed.insert(scope) {
                return false;
            }
            at = match self.next.get(&scope) {
                Some(Link::Target(target)) => self.owners.get(target).copied(),
                Some(Link::Parent(parent)) => Some(*parent),
                None => None,
            };
        }
        false
    }
}

/// 実行ファイルの名も読むクラス名か（`LookRequest::needs_exe` に渡す）。
pub fn needs_exe(class: &str) -> bool {
    SHELL_CLASSES.iter().any(|(shell, _)| *shell == class)
}

/// 実行ファイルの名が読めない窓は、見えない所へ座らせないためシェルの窓とみなす。
fn is_shell(facts: &WindowFacts) -> bool {
    match &facts.exe {
        Some(exe) => SHELL_CLASSES
            .iter()
            .any(|(class, shell)| *class == facts.class && shell.eq_ignore_ascii_case(exe)),
        None => needs_exe(&facts.class),
    }
}

/// 座れない理由（座れるなら `None`）。`named` は `@`・`#` で名指したか。
///
/// 変わらない理由を、後から座れるようになりうる理由より先に返す。
pub fn unsittable(
    facts: &WindowFacts,
    named: bool,
    own_process: u32,
    me: SeatScope,
    links: &SeatLinks,
) -> Option<Unsittable> {
    if facts.owned {
        Some(Unsittable::Owned)
    } else if !named && facts.process == own_process {
        Some(Unsittable::OwnProcess)
    } else if !named && is_shell(facts) {
        Some(Unsittable::Shell)
    } else if links.leads_back(facts.id, me) {
        Some(Unsittable::LoopsBack)
    } else if facts.minimized {
        Some(Unsittable::Minimized)
    } else if !facts.visible {
        Some(Unsittable::Hidden)
    } else if facts.cloaked {
        Some(Unsittable::Cloaked)
    } else if facts.frame.is_none() {
        Some(Unsittable::FrameUnreadable)
    } else {
        None
    }
}

/// 読んだ窓の列から番号で引いた窓に座れるか。列に無い窓は [`Unsittable::Missing`]。
pub fn sittable_in(
    view: &WindowView,
    id: WindowId,
    named: bool,
    me: SeatScope,
    links: &SeatLinks,
) -> Result<SeatTarget, Unsittable> {
    let facts = view
        .windows
        .iter()
        .find(|facts| facts.id == id)
        .ok_or(Unsittable::Missing)?;
    if let Some(reason) = unsittable(facts, named, view.own_process, me, links) {
        return Err(reason);
    }
    let frame = facts.frame.ok_or(Unsittable::FrameUnreadable)?;
    Ok(SeatTarget {
        id,
        frame: RectPx {
            left: frame.left,
            top: frame.top,
            right: frame.right,
            bottom: frame.bottom,
        },
    })
}
