//! 手続きのテストの支え。
//!
//! 偽の口 [`FakePorts`] は、口への呼び出しを順に記録し、台本どおりに応える。展開は本物の
//! `areka-nar` を一時の根へ走らせる（`install_elsewhere`／`overwrite_running` の中で
//! `archive.install` を呼ぶ）。書庫は `sample_ghost_kit` の `nar_writer` で組む。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use areka_nar::{
    InstallOutcome, InstallRequest, IoPhase, NarArchive, NarError, SingleRoot, SurvivingTree,
};
use log_capture_kit::{CapturedEvent, capture};
use sample_ghost_kit::{NarBuilder, install_txt};
use temp_path_kit::TempPath;

use super::{InstallPorts, InstalledRecord, Overwritten, Raised};
use crate::install::judge::GhostFacts;
use crate::install::package_notice::PackageNotice;
use crate::install::terms::TermsNotice;
use crate::install::{InstallOrder, InstallOrigin};
use areka_session::alert::YesNo;
use areka_session::descript_file_test_support::write_descript;

/// 起動中のゴーストのフォルダ名。
pub(in crate::install) const RUNNING: &str = "running";
/// 起動中のゴーストの `sakura.name`。
pub(in crate::install) const RUNNING_SAKURA: &str = "さくら";
/// 起動中のゴーストの `install.accept` の 2 番目の名前。
pub(super) const RUNNING_ALIAS: &str = "kinoko";

/// 口への呼び出し 1 回。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::install) enum Call {
    Raise(&'static str, Vec<String>),
    Facts,
    Ask(TermsNotice),
    Elsewhere(Option<String>),
    Overwrite(Option<String>),
    Record(InstalledRecord),
    Warn {
        title: String,
        body: String,
    },
    BeginContent {
        archive: PathBuf,
        folder: String,
    },
    ContentsDone,
    WarnPackage {
        archive: PathBuf,
        notice: PackageNotice,
    },
    ExitStarted,
}

/// `overwrite_running` の応え方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::install) enum OverwriteScript {
    /// 本物の `areka-nar` で入れる。
    Run,
    /// もう起動中のゴーストではない（書庫を返す）。
    NotRunning,
    Closed,
}

/// 台本どおりに応える偽の口。根は一時フォルダで、起動中のゴースト `running` が居る。
pub(in crate::install) struct FakePorts {
    pub root: TempPath,
    pub facts: Option<GhostFacts>,
    /// 真なら、入れた後の記録を最後にゴーストが居なくなる（素性が None になる）。
    pub gone_after_record: bool,
    /// イベントごとの応え（無ければ返事なし）。
    pub replies: HashMap<&'static str, Raised>,
    pub terms_answer: YesNo,
    /// 在れば、利用条件の答えを待つ間に起きること。
    pub during_terms: Option<Box<dyn Fn()>>,
    /// 真なら `install_elsewhere` が入らずに None を返す。
    pub elsewhere_closed: bool,
    /// 在れば `install_elsewhere` が入れずに確定の段の I/O の失敗を返す（生き残りはこの列）。
    pub elsewhere_error: Option<Vec<SurvivingTree>>,
    pub overwrite: OverwriteScript,
    /// 在れば、起動中のゴーストを入れた後の素性の `sakura.name`。
    pub sakura_after_overwrite: Option<&'static str>,
    /// `exit_started` の答え。
    pub exit_started: bool,
    pub calls: Vec<Call>,
}

impl FakePorts {
    pub(in crate::install) fn new() -> Self {
        let root = TempPath::under_target("install-procedure");
        let master = root
            .path()
            .join("ghost")
            .join(RUNNING)
            .join("ghost")
            .join("master");
        write_descript(
            &master,
            &format!("sakura.name,{RUNNING_SAKURA}\r\ninstall.accept,x,{RUNNING_ALIAS}"),
        );
        let facts = GhostFacts {
            roots: areka_ghost::BasewareRoots::single(root.path().to_path_buf()),
            dir: root.path().join("ghost").join(RUNNING),
            folder: Some(RUNNING.to_owned()),
            running_dir: None,
            name: "Running".to_owned(),
            sakura_name: Some(RUNNING_SAKURA.to_owned()),
            install_accept: vec!["x".to_owned(), RUNNING_ALIAS.to_owned()],
        };
        FakePorts {
            root,
            facts: Some(facts),
            gone_after_record: false,
            replies: HashMap::new(),
            terms_answer: YesNo::Yes,
            during_terms: None,
            elsewhere_closed: false,
            elsewhere_error: None,
            overwrite: OverwriteScript::Run,
            sakura_after_overwrite: None,
            exit_started: false,
            calls: Vec::new(),
        }
    }

    /// 根の下のパス。
    pub(in crate::install) fn under_root(&self, relative: &str) -> PathBuf {
        relative
            .split('/')
            .fold(self.root.path().to_path_buf(), |path, part| path.join(part))
    }

    /// 送られたイベント（名前と Reference）を順に。
    pub(in crate::install) fn raised(&self) -> Vec<(&'static str, Vec<String>)> {
        self.calls
            .iter()
            .filter_map(|call| match call {
                Call::Raise(id, refs) => Some((*id, refs.clone())),
                _ => None,
            })
            .collect()
    }

    /// 飛ばした同梱の警告（題名と本文）を順に。
    pub(in crate::install) fn warned(&self) -> Vec<(String, String)> {
        self.calls
            .iter()
            .filter_map(|call| match call {
                Call::Warn { title, body } => Some((title.clone(), body.clone())),
                _ => None,
            })
            .collect()
    }

    /// 送られたイベントの名前を順に。
    pub(in crate::install) fn raised_ids(&self) -> Vec<&'static str> {
        self.raised().into_iter().map(|(id, _)| id).collect()
    }

    fn install(
        &self,
        archive: &NarArchive,
        target_ghost: Option<&str>,
    ) -> Result<InstallOutcome, NarError> {
        archive.install(&InstallRequest {
            roots: &SingleRoot(self.root.path()),
            target_ghost,
        })
    }
}

impl InstallPorts for FakePorts {
    // 呼び出しの列には載せない（手続きの判定は書庫ごとのイベントの列で足りる）。
    fn begin_archive(&mut self, _path: &Path) {}

    fn raise(&mut self, id: &'static str, references: Vec<String>) -> Raised {
        self.calls.push(Call::Raise(id, references));
        self.replies.get(id).copied().unwrap_or(Raised::NoReply)
    }

    fn ghost_facts(&mut self) -> Option<GhostFacts> {
        self.calls.push(Call::Facts);
        self.facts.clone()
    }

    fn ask_terms(&mut self, _title: &str, notice: &TermsNotice) -> YesNo {
        self.calls.push(Call::Ask(notice.clone()));
        if let Some(happen) = &self.during_terms {
            happen();
        }
        self.terms_answer
    }

    fn install_elsewhere(
        &mut self,
        archive: &NarArchive,
        target_ghost: Option<&str>,
    ) -> Option<Result<InstallOutcome, NarError>> {
        self.calls
            .push(Call::Elsewhere(target_ghost.map(str::to_owned)));
        if self.elsewhere_closed {
            return None;
        }
        if let Some(survivors) = &self.elsewhere_error {
            return Some(Err(NarError::Io {
                archive: PathBuf::from("fake.nar"),
                phase: IoPhase::Commit,
                path: self.root.path().to_path_buf(),
                source: std::io::Error::other("偽の確定の失敗"),
                committed: Vec::new(),
                rolled_back: survivors.is_empty(),
                survivors: survivors.clone().into_boxed_slice(),
            }));
        }
        Some(self.install(archive, target_ghost))
    }

    fn overwrite_running(
        &mut self,
        archive: NarArchive,
        target_ghost: Option<String>,
    ) -> Overwritten {
        self.calls.push(Call::Overwrite(target_ghost.clone()));
        match self.overwrite {
            OverwriteScript::Run => {
                let result = self.install(&archive, target_ghost.as_deref());
                if let (Some(sakura), Some(facts)) = (self.sakura_after_overwrite, &mut self.facts)
                {
                    facts.sakura_name = Some(sakura.to_owned());
                }
                Overwritten::Ran(result)
            }
            OverwriteScript::NotRunning => Overwritten::NotRunning(archive),
            OverwriteScript::Closed => Overwritten::Closed,
        }
    }

    fn record(&mut self, record: InstalledRecord) {
        self.calls.push(Call::Record(record));
        if self.gone_after_record {
            self.facts = None;
        }
    }

    fn warn_skipped(&mut self, title: &str, body: &str) {
        self.calls.push(Call::Warn {
            title: title.to_owned(),
            body: body.to_owned(),
        });
    }

    fn begin_content(&mut self, path: &Path, folder: &str) {
        self.calls.push(Call::BeginContent {
            archive: path.to_path_buf(),
            folder: folder.to_owned(),
        });
    }

    fn contents_done(&mut self) {
        self.calls.push(Call::ContentsDone);
    }

    fn warn_package(&mut self, archive: &Path, notice: PackageNotice) {
        // 手続きの記録との前後を見るため、同じ列に印を残す。
        tracing::info!(event = "fake_warn_package");
        self.calls.push(Call::WarnPackage {
            archive: archive.to_path_buf(),
            notice,
        });
    }

    fn exit_started(&mut self) -> bool {
        tracing::info!(event = "fake_exit_started");
        self.calls.push(Call::ExitStarted);
        self.exit_started
    }
}

/// 書庫を一時フォルダへ書き、そのパスを返す（フォルダは `dir` が生きている間だけ在る）。
pub(crate) fn write_nar(dir: &TempPath, file: &str, builder: NarBuilder) -> PathBuf {
    let path = dir.child(file);
    builder.write_to(&path).expect("書庫を置ける");
    path
}

/// `run_one` が書く書庫のファイル名。
pub(in crate::install) const ARCHIVE: &str = "archive.nar";

/// 本物の書庫 1 本（ファイル名は `ARCHIVE`）を偽の口で一周させ、記録ごと返す。
pub(in crate::install) fn run_one(
    ports: &mut FakePorts,
    builder: NarBuilder,
) -> (Vec<super::ArchiveEnd>, Vec<CapturedEvent>) {
    let dir = TempPath::under_target("install-procedure-nar");
    let nar = write_nar(&dir, ARCHIVE, builder);
    capture(|| super::run_order(&order_of(&[&nar]), ports))
}

/// 書庫を並べた依頼を偽の口で一周させ、記録ごと返す。
pub(in crate::install) fn run_many(
    ports: &mut FakePorts,
    builders: Vec<NarBuilder>,
) -> (Vec<super::ArchiveEnd>, Vec<CapturedEvent>) {
    let dir = TempPath::new("install-procedure-nar");
    let paths: Vec<PathBuf> = builders
        .into_iter()
        .enumerate()
        .map(|(index, builder)| write_nar(&dir, &format!("archive{index}.nar"), builder))
        .collect();
    let order = order_of(&paths.iter().map(PathBuf::as_path).collect::<Vec<_>>());
    capture(|| super::run_order(&order, ports))
}

/// 書庫を並べた依頼（出どころはメニュー）。
pub(crate) fn order_of(archives: &[&Path]) -> InstallOrder {
    InstallOrder {
        seat: None,
        archives: archives.iter().map(|path| path.to_path_buf()).collect(),
        origin: InstallOrigin::Menu,
    }
}

/// ゴースト（`directory` を選べる・`extra` で `install.txt` に行を足す）。
pub(crate) fn ghost_nar(directory: &str, extra: &[&str]) -> NarBuilder {
    let directory_line = format!("directory,{directory}");
    let mut lines = vec![
        "charset,UTF-8",
        "type,ghost",
        "name,あたらしい",
        directory_line.as_str(),
    ];
    lines.extend_from_slice(extra);
    NarBuilder::new()
        .file("install.txt", &install_txt(&lines))
        .done()
        .file(
            "ghost/master/descript.txt",
            b"charset,UTF-8\r\nname,Newbie\r\n",
        )
        .done()
}

/// バルーン `kaku`（目録の名前は `Kaku`）を同梱したゴースト。
pub(super) fn ghost_with_balloon_nar() -> NarBuilder {
    ghost_with_balloon_descript(b"charset,UTF-8\r\nname,Kaku\r\n")
}

/// バルーン `kaku` を同梱したゴースト（同梱バルーンの `descript.txt` を選べる）。
pub(super) fn ghost_with_balloon_descript(descript: &[u8]) -> NarBuilder {
    ghost_nar(
        "newbie",
        &["balloon.directory,kaku", "balloon.source.directory,kaku"],
    )
    .file("kaku/descript.txt", descript)
    .done()
}

/// バルーン。
pub(crate) fn balloon_nar() -> NarBuilder {
    NarBuilder::new()
        .file(
            "install.txt",
            &install_txt(&[
                "charset,UTF-8",
                "type,balloon",
                "name,まるい",
                "directory,round",
            ]),
        )
        .done()
        .file("descript.txt", b"charset,UTF-8\r\nname,Round\r\n")
        .done()
}

/// `accept` 付きのシェル（`extra` で `install.txt` に行を足す）。
pub(crate) fn shell_nar(accept: &str, extra: &[&str]) -> NarBuilder {
    let accept_line = format!("accept,{accept}");
    let mut lines = vec![
        "charset,UTF-8",
        "type,shell",
        "name,きがえ",
        "directory,dress",
        accept_line.as_str(),
    ];
    lines.extend_from_slice(extra);
    NarBuilder::new()
        .file("install.txt", &install_txt(&lines))
        .done()
        .file("descript.txt", b"charset,UTF-8\r\nname,Dress\r\n")
        .done()
}

/// 利用条件 `terms.txt` を足す。
pub(crate) fn with_terms(builder: NarBuilder) -> NarBuilder {
    builder
        .file("terms.txt", b"charset,UTF-8\r\nterms body\r\n")
        .done()
}

/// byte 値 1 で繋ぐ。
pub(crate) fn joined(values: &[&str]) -> String {
    values.join("\u{1}")
}

/// `accept` 付きの追加ファイル。
pub(crate) fn supplement_nar(accept: &str) -> NarBuilder {
    let accept_line = format!("accept,{accept}");
    NarBuilder::new()
        .file(
            "install.txt",
            &install_txt(&[
                "charset,UTF-8",
                "type,supplement",
                "name,ついか",
                "directory,extra",
                accept_line.as_str(),
            ]),
        )
        .done()
        .file("ghost/master/extra.dic", b"extra")
        .done()
}
