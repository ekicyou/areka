//! 試験用の DLL の働きを選ぶ設定ファイル（`<DLL の幹>.testcfg`）の読み。

use std::path::Path;

use encoding_rs::Encoding;

/// 設定ファイルの中身。既定は、受けた台詞をそのまま返す働き。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    pub append: Option<String>,
    /// 書かれたとおりの名前と、その文字コード。
    pub reply_charset: Option<(String, &'static Encoding)>,
    pub status: Option<u16>,
    pub load_fail: Option<()>,
    pub hang_request: Option<()>,
    pub hang_unload: Option<()>,
    pub exit_request: Option<()>,
    pub request_mark: Option<String>,
    pub unload_mark: Option<String>,
}

impl Settings {
    /// 1 行に 1 つの `名前=値` を読む。知らない行・読めない値・空行・同じ行の繰り返しはエラー。
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut settings = Self::default();
        for line in text.lines() {
            settings
                .read_line(line)
                .ok_or_else(|| format!("bad settings line: {line:?}"))?;
        }
        Ok(settings)
    }

    fn read_line(&mut self, line: &str) -> Option<()> {
        let (name, value) = line.split_once('=').filter(|(_, v)| !v.is_empty())?;
        match (name, value) {
            ("append", word) => set(&mut self.append, word.into()),
            ("reply_charset", label) => {
                let encoding = Encoding::for_label(label.as_bytes())
                    // UTF-16 などは encoding_rs が UTF-8 で書くので、名乗りと中身が食い違う。
                    .filter(|e| e.output_encoding() == *e)?;
                set(&mut self.reply_charset, (label.into(), encoding))
            }
            ("status", digits) if digits.len() == 3 => {
                let status = digits.parse().ok().filter(|n| (100..=999).contains(n))?;
                set(&mut self.status, status)
            }
            ("load", "fail") => set(&mut self.load_fail, ()),
            ("hang", "request") => set(&mut self.hang_request, ()),
            ("hang", "unload") => set(&mut self.hang_unload, ()),
            ("exit", "request") => set(&mut self.exit_request, ()),
            ("request_mark", file) if is_file_name(file) => {
                set(&mut self.request_mark, file.into())
            }
            ("unload_mark", file) if is_file_name(file) => set(&mut self.unload_mark, file.into()),
            _ => None,
        }
    }
}

fn is_file_name(value: &str) -> bool {
    Path::new(value).file_name() == Some(value.as_ref())
}

fn set<T>(slot: &mut Option<T>, value: T) -> Option<()> {
    slot.replace(value).is_none().then_some(())
}

#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;
