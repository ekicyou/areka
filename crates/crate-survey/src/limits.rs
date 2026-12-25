//! 許す値の表（版 1）の読み取りと確かめ。表を書く口は持たない。

use toml::{Table, Value};

use crate::workspace::DepKind;

/// 許す値の表。行は書いた順。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitTable {
    pub rows: Vec<LimitRow>,
}

/// 表の行 1 つ。`number` は 1 からの行の番号。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitRow {
    pub number: usize,
    pub metric: Metric,
    pub max: u64,
    pub reason: String,
}

/// 門の対象の数と、その鍵。`None` の鍵は全体を指す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Metric {
    InternalDeps {
        crate_name: Option<String>,
    },
    RedundantDeps {
        crate_name: Option<String>,
    },
    DepLevel {
        crate_name: String,
    },
    DepEdge {
        from: String,
        to: String,
        kind: DepKind,
    },
    Reexports {
        crate_name: Option<String>,
        class: ClassFilter,
    },
    NonOwnerRoutes {
        owner: String,
        item: String,
        class: ClassFilter,
    },
    Hooks {
        crate_name: Option<String>,
        bundle: Option<String>,
    },
    /// `tree` はクレートの名前と、そのフォルダからの相対パスの組。
    TestTreeLines {
        tree: Option<(String, String)>,
    },
    SrcRootFiles {
        crate_name: String,
    },
}

/// 行が数える区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassFilter {
    Prod,
    Test,
    All,
}

const FIELDS: [&str; 10] = [
    "metric", "crate", "to", "kind", "item", "class", "bundle", "tree", "max", "reason",
];

/// 表の文を読む。誤りは、見つかった物を全部返す。
pub fn parse(text: &str) -> Result<LimitTable, Vec<String>> {
    let document: Table = toml::from_str(text).map_err(|error| vec![syntax_fault(text, &error)])?;
    // 版が違う表は行の読み方も違いうるので、行は確かめない。
    match document.get("version") {
        Some(Value::Integer(1)) => {}
        Some(_) => return Err(vec!["`version` must be 1".to_owned()]),
        None => return Err(vec!["missing `version`".to_owned()]),
    }
    let mut faults: Vec<String> = document
        .keys()
        .filter(|key| !matches!(key.as_str(), "version" | "limit"))
        .map(|key| format!("unknown field `{key}`"))
        .collect();
    let entries: &[Value] = match document.get("limit") {
        None => &[],
        Some(Value::Array(entries)) => entries,
        Some(_) => {
            faults.push("`limit` must be an array of tables".to_owned());
            &[]
        }
    };
    let mut rows = Vec::new();
    let mut seen: Vec<(usize, Metric)> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let number = index + 1;
        let Value::Table(table) = entry else {
            faults.push(format!("limit {number}: must be a table"));
            continue;
        };
        let mut row = RowReader {
            table,
            label: format!("limit {number}"),
            used: Vec::new(),
            faults: &mut faults,
        };
        let metric = row.metric();
        let max = row.max();
        let reason = row.reason();
        let Some(metric) = metric else {
            continue;
        };
        match seen.iter().find(|(_, other)| *other == metric) {
            Some((first, _)) => {
                let fault = format!("same metric and keys as limit {first}");
                row.fault(&fault);
            }
            None => seen.push((number, metric.clone())),
        }
        if let (Some(max), Some(reason)) = (max, reason) {
            rows.push(LimitRow {
                number,
                metric,
                max,
                reason,
            });
        }
    }
    if faults.is_empty() {
        Ok(LimitTable { rows })
    } else {
        Err(faults)
    }
}

/// TOML の失敗の文はソースの抜き出しを含むので、場所だけを出す。
fn syntax_fault(text: &str, error: &toml::de::Error) -> String {
    let Some(span) = error.span() else {
        return "not valid TOML".to_owned();
    };
    let (mut line, mut column) = (1, 1);
    for (_, c) in text.char_indices().take_while(|(at, _)| *at < span.start) {
        if c == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    format!("not valid TOML at line {line}, column {column}")
}

/// 行 1 つの読み取り。読んだ鍵を覚え、残りを誤りにする。
struct RowReader<'a> {
    table: &'a Table,
    label: String,
    used: Vec<&'static str>,
    faults: &'a mut Vec<String>,
}

impl<'a> RowReader<'a> {
    fn fault(&mut self, what: &str) {
        self.faults.push(format!("{}: {what}", self.label));
    }

    fn optional(&mut self, key: &'static str) -> Option<&'a str> {
        self.used.push(key);
        let value = self.table.get(key)?;
        if value.as_str().is_none() {
            self.fault(&format!("`{key}` must be a string"));
        }
        value.as_str()
    }

    fn required(&mut self, key: &'static str) -> Option<&'a str> {
        if !self.table.contains_key(key) {
            self.fault(&format!("missing `{key}`"));
        }
        self.optional(key)
    }

    fn owned(&mut self, key: &'static str) -> Option<String> {
        self.optional(key).map(str::to_owned)
    }

    fn required_owned(&mut self, key: &'static str) -> Option<String> {
        self.required(key).map(str::to_owned)
    }

    fn class(&mut self) -> Option<ClassFilter> {
        match self.required("class")? {
            "prod" => Some(ClassFilter::Prod),
            "test" => Some(ClassFilter::Test),
            "all" => Some(ClassFilter::All),
            _ => {
                self.fault("`class` must be one of prod, test, all");
                None
            }
        }
    }

    fn kind(&mut self) -> Option<DepKind> {
        match self.required("kind")? {
            "normal" => Some(DepKind::Normal),
            "dev" => Some(DepKind::Dev),
            "build" => Some(DepKind::Build),
            "optional" => Some(DepKind::Optional),
            _ => {
                self.fault("`kind` must be one of normal, dev, build, optional");
                None
            }
        }
    }

    /// 数の名前と鍵を読む。その数の鍵に誤りがあれば `None`。
    fn metric(&mut self) -> Option<Metric> {
        let name = self.required("metric");
        if let Some(name) = name {
            self.label = format!("{} ({name})", self.label);
        }
        let before = self.faults.len();
        let metric = name
            .and_then(|name| self.keys(name))
            .filter(|_| self.faults.len() == before);
        // 知らない数では、どの鍵が使えるかを決められない。
        let known_metric = self.used.len() > 1;
        for key in self.table.keys() {
            if !FIELDS.contains(&key.as_str()) {
                self.fault(&format!("unknown field `{key}`"));
            } else if known_metric
                && !matches!(key.as_str(), "max" | "reason")
                && !self.used.contains(&key.as_str())
            {
                self.fault(&format!("`{key}` cannot be used with this metric"));
            }
        }
        metric
    }

    fn keys(&mut self, name: &str) -> Option<Metric> {
        Some(match name {
            "internal_deps" => Metric::InternalDeps {
                crate_name: self.owned("crate"),
            },
            "redundant_deps" => Metric::RedundantDeps {
                crate_name: self.owned("crate"),
            },
            "dep_level" => Metric::DepLevel {
                crate_name: self.required_owned("crate")?,
            },
            "dep_edge" => {
                let from = self.required_owned("crate");
                let to = self.required_owned("to");
                let kind = self.kind();
                Metric::DepEdge {
                    from: from?,
                    to: to?,
                    kind: kind?,
                }
            }
            "reexports" => {
                let crate_name = self.owned("crate");
                Metric::Reexports {
                    crate_name,
                    class: self.class()?,
                }
            }
            "non_owner_routes" => {
                let owner = self.required_owned("crate");
                let item = self.required_owned("item");
                let class = self.class();
                Metric::NonOwnerRoutes {
                    owner: owner?,
                    item: item?,
                    class: class?,
                }
            }
            "hooks" => {
                let crate_name = self.owned("crate");
                let bundle = self.owned("bundle");
                if bundle.is_some() && !self.table.contains_key("crate") {
                    self.fault("`bundle` requires `crate`");
                }
                Metric::Hooks { crate_name, bundle }
            }
            "test_tree_lines" => {
                if self.table.contains_key("crate") != self.table.contains_key("tree") {
                    self.fault("`crate` and `tree` must be given together");
                }
                let tree = self.owned("crate").zip(self.owned("tree"));
                Metric::TestTreeLines { tree }
            }
            "src_root_files" => Metric::SrcRootFiles {
                crate_name: self.required_owned("crate")?,
            },
            _ => {
                self.fault("unknown metric");
                return None;
            }
        })
    }

    fn max(&mut self) -> Option<u64> {
        let Some(value) = self.table.get("max") else {
            self.fault("missing `max`");
            return None;
        };
        let max = value.as_integer().and_then(|max| u64::try_from(max).ok());
        if max.is_none() {
            self.fault("`max` must be a non-negative integer");
        }
        max
    }

    fn reason(&mut self) -> Option<String> {
        let reason = self.required("reason")?;
        if reason.trim().is_empty() {
            self.fault("`reason` is empty");
            return None;
        }
        Some(reason.to_owned())
    }
}

#[cfg(test)]
#[path = "limits_tests.rs"]
mod tests;
