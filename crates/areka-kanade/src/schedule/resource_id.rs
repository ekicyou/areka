//! SHIORI の資源の名前（固定の名前と番号つきの名前）。

use crate::msg::EventId;

/// SHIORI の資源の名前。固定の名前は許可表で、番号つきの名前は型で許可の族を示す。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ResourceId {
    /// 許可表（`ALLOWED_RESOURCE_IDS`）で判定する固定の名前。
    Fixed(&'static str),
    /// `char{n}.<名前>` の族の名前（[`ResourceId::popupmenu_visible`] と [`ResourceId::char_default_position`] だけが作る）。
    Numbered(NumberedResource),
}

/// `char{n}.<名前>` の族の名前。欄は外から組めない。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NumberedResource {
    wire: String,
    origin: &'static str,
}

impl NumberedResource {
    /// SHIORI へ渡る綴り。
    pub fn as_str(&self) -> &str {
        &self.wire
    }

    /// 要求の記録の名札（作り手ごとに違う）。
    pub fn origin(&self) -> &'static str {
        self.origin
    }
}

impl ResourceId {
    /// スコープのメニューの表示可否の資源名（0 は `sakura.`・1 は `kero.`・2 以上は `char{n}.`）。
    pub fn popupmenu_visible(scope: u32) -> ResourceId {
        match scope {
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#sakura.popupmenu.visible:1
            0 => ResourceId::Fixed("sakura.popupmenu.visible"),
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#kero.popupmenu.visible:1
            1 => ResourceId::Fixed("kero.popupmenu.visible"),
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#char_2a.popupmenu.visible:1
            n => ResourceId::Numbered(NumberedResource {
                wire: format!("char{n}.popupmenu.visible"),
                origin: "char*.popupmenu.visible",
            }),
        }
    }

    /// `char{n}` の既定位置の語（`defaultx`・`defaulty`・`defaultleft`・`defaulttop`）の資源名。4 語以外は `None`。
    pub fn char_default_position(scope: u32, word: &'static str) -> Option<ResourceId> {
        let origin = match word {
            "defaultx" => "char*.defaultx",
            "defaulty" => "char*.defaulty",
            "defaultleft" => "char*.defaultleft",
            "defaulttop" => "char*.defaulttop",
            _ => return None,
        };
        Some(ResourceId::Numbered(NumberedResource {
            wire: format!("char{scope}.{word}"),
            origin,
        }))
    }

    /// SHIORI へ渡る綴り。
    pub fn as_str(&self) -> &str {
        match self {
            ResourceId::Fixed(id) => id,
            ResourceId::Numbered(numbered) => numbered.as_str(),
        }
    }

    /// SHIORI へ問い合わせてよい名前か。
    pub fn is_allowed(&self) -> bool {
        match self {
            ResourceId::Fixed(id) => crate::schedule::resources::is_allowed_resource_id(id),
            ResourceId::Numbered(_) => true,
        }
    }

    pub(crate) fn event_id(&self) -> EventId {
        match self {
            ResourceId::Fixed(id) => EventId::Static(id),
            ResourceId::Numbered(numbered) => EventId::NumberedResource(numbered.clone()),
        }
    }
}

#[cfg(test)]
#[path = "resource_id_tests.rs"]
mod tests;
