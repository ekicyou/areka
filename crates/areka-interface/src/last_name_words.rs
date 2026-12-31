//! 起こすたびにゴーストの記憶へ載せ直す、置換語 2 つの値。

use bevy_ecs::prelude::Resource;

/// 置換語 `lastghostname`・`lastobjectname` の値（プロセスで 1 つ・書くまでは World に無い）。
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct LastNameWords {
    /// `%lastghostname` の値。
    pub ghost: Option<String>,
    /// `%lastobjectname` の値。
    pub object: Option<String>,
}

impl LastNameWords {
    /// 値の在る語だけを、載せる形（語と値の組）にする。
    pub fn flat(&self) -> Vec<(String, String)> {
        [
            ("lastghostname", &self.ghost),
            ("lastobjectname", &self.object),
        ]
        .into_iter()
        .filter_map(|(word, value)| Some((word.to_string(), value.clone()?)))
        .collect()
    }
}

#[cfg(test)]
#[path = "last_name_words_tests.rs"]
mod tests;
