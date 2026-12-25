//! お座りの相手にしてよい窓の見分け（座れない理由・シェルの窓・自分に戻る相手）と、相手の窓・見張る窓の選び方。

use std::collections::{HashMap, HashSet};

use wintf::ecs::window::{WindowFacts, WindowId, WindowView};

use super::super::osuwari_args::OsuwariTarget;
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

/// その相手になった理由か、相手が無い理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetReason {
    /// 前面の窓。
    Foreground,
    /// 直前に座れた窓。
    LastSat,
    /// `@文字列` に当たった窓。
    Title,
    /// `#数値` の窓。
    Handle,
    NotFound(Unsittable),
    /// 見張りを登録できない。
    WatchFailed,
}

/// 選んだ相手と、次の選びへ渡すもの。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetPick {
    pub target: Option<SeatTarget>,
    /// 次に渡す「直前に座れた窓」。
    pub last: Option<WindowId>,
    /// 変わると答えが変わりうる窓（見張る窓・昇順・重複なし）。
    pub watch: Vec<WindowId>,
    pub reason: TargetReason,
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
pub(super) fn is_shell(facts: &WindowFacts) -> bool {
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
pub(super) fn sittable_in(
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

/// お座りの相手の窓と、見張る窓を選ぶ。`last` は直前に座れた窓。
///
/// `view` には前面の窓と `last` と `#数値` の窓を、`@文字列` では題名つきの窓の列も読んでおく。
pub fn pick_target(
    target: &OsuwariTarget,
    last: Option<WindowId>,
    view: &WindowView,
    me: SeatScope,
    links: &SeatLinks,
) -> TargetPick {
    let (hits, reason) = match target {
        OsuwariTarget::Fix => {
            return TargetPick {
                target: None,
                last,
                watch: Vec::new(),
                reason: TargetReason::NotFound(Unsittable::Missing),
            };
        }
        OsuwariTarget::Active => (
            view.foreground.into_iter().collect(),
            TargetReason::Foreground,
        ),
        OsuwariTarget::Title(text) => (titled(view, text), TargetReason::Title),
        OsuwariTarget::Handle(number) => (
            isize::try_from(*number).map(WindowId).into_iter().collect(),
            TargetReason::Handle,
        ),
    };
    let named = *target != OsuwariTarget::Active;
    let look = |id| sittable_in(view, id, named, me, links);
    let fallback = last.filter(|_| !named);

    let found = hits
        .iter()
        .find_map(|&id| Some((look(id).ok()?, reason)))
        .or_else(|| Some((look(fallback?).ok()?, TargetReason::LastSat)));
    let last = match found {
        Some((target, _)) => Some(target.id),
        None => last.filter(|&id| look(id) != Err(Unsittable::Missing)),
    };
    let reason = match found {
        Some((_, reason)) => reason,
        None => TargetReason::NotFound(
            fallback
                .or(hits.first().copied())
                .and_then(|id| look(id).err())
                .unwrap_or(Unsittable::Missing),
        ),
    };
    let mut watch: Vec<_> = hits
        .into_iter()
        .chain(last)
        .filter(|&id| match look(id) {
            Err(
                Unsittable::Missing
                | Unsittable::Owned
                | Unsittable::OwnProcess
                | Unsittable::Shell,
            ) => false,
            // 自分の窓は座れるようにならないが、ほかのキャラクターの窓は、そのキャラクターが相手を替えれば座れる。
            Err(Unsittable::LoopsBack) => links.owners.get(&id) != Some(&me),
            _ => true,
        })
        .collect();
    watch.sort_unstable();
    watch.dedup();
    TargetPick {
        target: found.map(|(target, _)| target),
        last,
        watch,
        reason,
    }
}

/// 題名に `text` を含む窓（手前から）。大文字と小文字は Unicode の決まりで小文字にそろえて比べる。
fn titled(view: &WindowView, text: &str) -> Vec<WindowId> {
    let text = text.to_lowercase();
    view.windows
        .iter()
        .filter(|facts| {
            facts
                .title
                .as_ref()
                .is_some_and(|title| title.to_lowercase().contains(&text))
        })
        .map(|facts| facts.id)
        .collect()
}
