//! メニューの計画。
//!
//! 登記の写し（枠と項目の列）と、照会で決まった項目名から、表示するメニューの構造
//! ——並びの表（[`super::layout`]）のとおりの行・区切り線・1 回の表示の中で一意な識別子・アクセスキー `&` の写し——
//! を作る純粋な計算を置く。OS の API にも World にも触れない。

use std::collections::HashMap;
use std::path::PathBuf;

use areka_reactor::MenuIcon;

use super::captions::CaptionMap;
use super::layout::{self, Group, Row};
use super::{Frame, ItemBody, MenuAction, MenuItem};

/// 表示するメニューの 1 要素。閉包を持たないので値として比べられる。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PlanEntry {
    /// 選べる項目。`id` は 1 回の表示の中で一意。
    Item {
        id: u32,
        label: String,
        enabled: bool,
        checked: bool,
        icon: Option<MenuIcon>,
    },
    /// 子項目を持つ見出し。見出し自体は選べないので識別子を持たない。
    Submenu {
        label: String,
        enabled: bool,
        children: Vec<PlanEntry>,
        icon: Option<MenuIcon>,
    },
    /// まとまりの間の区切り線。
    Separator,
}

/// 表示直前の計画。並びと、識別子から動作への逆引きを持つ。
pub(crate) struct MenuPlan {
    pub entries: Vec<PlanEntry>,
    /// 枠は、登記から作った項目だけが持つ。
    actions: HashMap<u32, (Option<Frame>, MenuAction)>,
    /// 選べる「選ぶ行」の識別子から、サムネイルを探すフォルダの並びを引く表。
    pub thumbnail_dirs: HashMap<u32, Vec<PathBuf>>,
}

impl MenuPlan {
    /// 登記に無い項目の列（文言と動作）から計画を作る。識別子は渡された順に 1 から振る。
    /// 文言の `&` は、呼び手が [`escape_ampersand`] で逃がしておく。
    pub(crate) fn from_items(items: Vec<(String, MenuAction)>) -> MenuPlan {
        let mut entries = Vec::new();
        let mut actions = HashMap::new();
        for (id, (label, action)) in (1..).zip(items) {
            entries.push(PlanEntry::Item {
                id,
                label,
                enabled: true,
                checked: false,
                icon: None,
            });
            actions.insert(id, (None, action));
        }
        MenuPlan {
            entries,
            actions,
            thumbnail_dirs: HashMap::new(),
        }
    }

    /// 選ばれた識別子から、その項目を登記した枠（登記に無い項目は `None`）と動作を引く。
    /// `Submenu` の見出しや区切り線、知らない識別子には `None`。
    pub(crate) fn action(&self, id: u32) -> Option<(Option<Frame>, MenuAction)> {
        self.actions
            .get(&id)
            .map(|(frame, action)| (*frame, action.clone()))
    }

    /// 選べる項目（[`PlanEntry::Item`]）の総数。サブメニューの子項目は数え、見出しと
    /// 区切り線は数えない。表示を記録する行の `items=`に使う。
    pub(crate) fn item_count(&self) -> usize {
        self.actions.len()
    }

    /// 先頭に項目 1 つと区切り線 1 つを足した計画を返す。
    /// 足す項目の識別子は今の最大（サブメニューの子も含む）＋1、ほかの要素は変えない。
    pub(crate) fn with_leading_item(
        mut self,
        label: String,
        frame: Frame,
        action: MenuAction,
    ) -> MenuPlan {
        let id = self.actions.keys().max().map_or(1, |max| max + 1);
        self.actions.insert(id, (Some(frame), action));
        self.entries.insert(0, PlanEntry::Separator);
        self.entries.insert(
            0,
            PlanEntry::Item {
                icon: None,
                id,
                label,
                enabled: true,
                checked: false,
            },
        );
        self
    }
}

/// 写しと項目名から計画を組み立てる。並び・まとめの見出し・区切り線は [`layout`] の表が決め、
/// `snapshot` の順は問わない（枠ごとに高々 1 つ）。
pub(crate) fn build(snapshot: Vec<(Frame, MenuItem)>, captions: &CaptionMap) -> MenuPlan {
    let mut items: HashMap<Frame, MenuItem> = snapshot.into_iter().collect();
    let mut entries: Vec<PlanEntry> = Vec::new();
    let mut actions = HashMap::new();
    let mut thumbnail_dirs = HashMap::new();
    let mut next_id = 1;
    let mut row_of = |frame: Frame| {
        let item = items.remove(&frame)?;
        Some(convert(
            frame,
            item,
            captions,
            &mut next_id,
            &mut actions,
            &mut thumbnail_dirs,
        ))
    };
    for section in layout::SECTIONS {
        let rows: Vec<PlanEntry> = section
            .iter()
            .filter_map(|row| match row {
                Row::Frame(frame) => row_of(*frame),
                Row::Group(group) => {
                    let children = group.frames.iter().filter_map(|f| row_of(*f)).collect();
                    group_entry(group, children)
                }
            })
            .collect();
        if !entries.is_empty() && !rows.is_empty() {
            entries.push(PlanEntry::Separator);
        }
        entries.extend(rows);
    }
    MenuPlan {
        entries,
        actions,
        thumbnail_dirs,
    }
}

/// まとめの見出し。子が無ければ出さず、選べる子が無ければ見出しも選べない。
fn group_entry(group: &Group, children: Vec<PlanEntry>) -> Option<PlanEntry> {
    let enabled = children.iter().any(|child| match child {
        PlanEntry::Item { enabled, .. } | PlanEntry::Submenu { enabled, .. } => *enabled,
        PlanEntry::Separator => false,
    });
    (!children.is_empty()).then(|| PlanEntry::Submenu {
        label: group.label.to_owned(),
        enabled,
        children,
        icon: Some(MenuIcon::Glyph(group.glyph)),
    })
}

/// 登記の 1 項目を計画の 1 要素へ写す。葉には識別子を払い出して動作を控え（選べる「選ぶ行」は
/// 探すフォルダも控え）、サブメニューは見出しに識別子を与えずに子項目へ降りる（＝識別子は深さ優先の出現順になる）。
fn convert(
    frame: Frame,
    item: MenuItem,
    captions: &CaptionMap,
    next_id: &mut u32,
    actions: &mut HashMap<u32, (Option<Frame>, MenuAction)>,
    thumbnail_dirs: &mut HashMap<u32, Vec<PathBuf>>,
) -> PlanEntry {
    let label = caption_for(&item, captions);
    let (action, dirs) = match item.body {
        ItemBody::Action(action) => (action, None),
        ItemBody::Choice {
            action,
            thumbnail_dirs,
        } => (action, Some(thumbnail_dirs)),
        ItemBody::Submenu(children) => {
            return PlanEntry::Submenu {
                label,
                enabled: item.enabled,
                icon: item.icon,
                children: children
                    .into_iter()
                    .map(|child| convert(frame, child, captions, next_id, actions, thumbnail_dirs))
                    .collect(),
            };
        }
    };
    let id = *next_id;
    *next_id += 1;
    actions.insert(id, (Some(frame), action));
    if let Some(dirs) = dirs.filter(|_| item.enabled) {
        thumbnail_dirs.insert(id, dirs);
    }
    PlanEntry::Item {
        id,
        label,
        enabled: item.enabled,
        checked: item.checked == Some(true),
        icon: item.icon,
    }
}

/// 項目の文言を決める。リソースの値が非空ならそのまま（`&` はアクセラレータ記法として
/// 素通し）、それ以外は登記された既定名をアクセラレータ用に写す。子項目も同じ。
fn caption_for(item: &MenuItem, captions: &CaptionMap) -> String {
    item.caption_resource
        .and_then(|id| captions.get(id))
        .filter(|caption| !caption.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| escape_ampersand(&item.label))
}

/// 登記者由来の文言の `&` を OS のアクセラレータ記法から逃がす（`&`→`&&`）。
pub(crate) fn escape_ampersand(label: &str) -> String {
    label.replace('&', "&&")
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod plan_tests;
