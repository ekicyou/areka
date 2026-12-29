//! ツールチップの定義リストのプロパティの読み手と、書きの受け手。
//!
//! `currentghost.seriko.tooltip.scope(ID).textlist` の件数・当たり判定名・文字を、読まれた時に定義リストの
//! 表から答える（プル）。文字への SET は同じ表を書き換える。値は表だけが持ち、保存に載せない。

use std::sync::Arc;

use areka_runtime::shell_tooltip_table::{ShellTooltipTable, TooltipSetError};
use areka_sylphya::{
    PropPath, PullShape, PullSource, Selector, SetHandler, SetRequest, SylphyaReader, selector_text,
};

/// 名前を `.` で割った、`scope(ID)`・`textlist`・`index(ID2)` の位置。
const SCOPE_AT: usize = 3;
const LIST_AT: usize = 4;
const INDEX_AT: usize = 5;

const NO_ENTRY: &str = "no tooltip definition at this index";

fn number(path: &PropPath, at: usize) -> Option<u32> {
    match path.segs.get(at)?.selector.as_ref()? {
        Selector::ByIndex(n) => Some(*n),
        Selector::ByName(_) => None,
    }
}

/// `textlist(当たり判定名)` の引く名前（数字だけの名前は 10 進の文字）。`textlist.index(ID2)` なら `None`。
fn region_name(path: &PropPath) -> Option<String> {
    Some(match path.segs.get(LIST_AT)?.selector.as_ref()? {
        Selector::ByName(name) => name.clone(),
        Selector::ByIndex(n) => n.to_string(),
    })
}

/// 読み手が答える項目。
#[derive(Clone, Copy)]
enum Item {
    Count,
    Name,
    Text,
}

struct TooltipSource {
    item: Item,
    table: ShellTooltipTable,
}

impl PullSource for TooltipSource {
    fn read(&self, path: &PropPath) -> Option<String> {
        let scope = number(path, SCOPE_AT)?;
        let entry = || match region_name(path) {
            Some(name) => self.table.by_name(scope, &name),
            None => self.table.by_index(scope, number(path, INDEX_AT)?),
        };
        match self.item {
            Item::Count => Some(self.table.count(scope).to_string()),
            Item::Name => entry().map(|e| e.name),
            Item::Text => entry().map(|e| e.text),
        }
    }
}

struct TooltipTextSetter(ShellTooltipTable);

impl SetHandler for TooltipTextSetter {
    fn set(&self, request: SetRequest<'_>) -> Result<(), &'static str> {
        let SetRequest {
            path,
            raw_key,
            value,
        } = request;
        let scope = number(path, SCOPE_AT).ok_or("the scope must be a non-negative integer")?;
        match region_name(path) {
            Some(name) => {
                // `textlist(007)` は `7` を引くので、綴りが大小のほかも違えば引く名前で足す。
                let spelled = selector_text(raw_key, LIST_AT)
                    .filter(|raw| raw.eq_ignore_ascii_case(&name))
                    .unwrap_or(&name);
                self.0.set_by_name(scope, spelled, value)
            }
            None => {
                let index = number(path, INDEX_AT).ok_or(NO_ENTRY)?;
                self.0.set_by_index(scope, index, value)
            }
        }
        .map_err(|error| match error {
            TooltipSetError::EmptyName => "the region name is empty",
            TooltipSetError::IndexOutOfRange => NO_ENTRY,
        })
    }
}

/// 5 つの形の読み手と、文字の 2 つの形の書きの受け手を登録する（`rewire_runtime_consumers` から・同期）。
/// `None`（毎フレームの配線が無い起動）は空の表で登録する。
pub(crate) fn wire(reader: &SylphyaReader, table: Option<ShellTooltipTable>) {
    let table = table.unwrap_or_else(|| {
        tracing::debug!(
            event = "shell_tooltips_no_wiring",
            "毎フレームの配線が無いので空のツールチップの定義リストで登録した"
        );
        ShellTooltipTable::default()
    });
    let setter = Arc::new(TooltipTextSetter(table.clone()));
    // `index(*)` は名前として読めないので、形は番号で書く（登録の形はどの番号でも同じ）。
    for (item, pattern) in [
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.seriko.tooltip.scope_28ID_29.textlist.count:1
        (
            Item::Count,
            "currentghost.seriko.tooltip.scope(*).textlist.count",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.seriko.tooltip.scope_28ID_29.textlist.index_28ID2_29.name:1
        (
            Item::Name,
            "currentghost.seriko.tooltip.scope(*).textlist.index(0).name",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.seriko.tooltip.scope_28ID_29.textlist.index_28ID2_29.text:1
        (
            Item::Text,
            "currentghost.seriko.tooltip.scope(*).textlist.index(0).text",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.seriko.tooltip.scope_28ID_29.textlist_28_5f53_305f_308a_5224_5b9a_540d_29.name:1
        (
            Item::Name,
            "currentghost.seriko.tooltip.scope(*).textlist(*).name",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.seriko.tooltip.scope_28ID_29.textlist_28_5f53_305f_308a_5224_5b9a_540d_29.text:1
        (
            Item::Text,
            "currentghost.seriko.tooltip.scope(*).textlist(*).text",
        ),
    ] {
        let shape = PullShape::parse(pattern).expect("固定の形は読める");
        if matches!(item, Item::Text) {
            reader.register_set(shape.clone(), setter.clone());
        }
        let table = table.clone();
        reader.register_pull(shape, Arc::new(TooltipSource { item, table }));
    }
}

#[cfg(test)]
#[path = "ghost_session_shell_tooltips_tests.rs"]
mod tests;
