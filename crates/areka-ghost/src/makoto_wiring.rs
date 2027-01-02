//! MAKOTO の鎖の材料（使う DLL と最初の文字コードの決め方、DLL 1 本の材料、待つ上限）と、起動での組み立て。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use areka_parsers::charset::DefaultEncoding;
use areka_parsers::package::{MountModel, ShioriMount, read_makoto_decl};
use areka_shiori_client::CharsetNegotiator;
use areka_shiori_client::helper_select::HelperSet;
use areka_shiori_client::process_host::request_timeout_from_env;

use crate::makoto_chain::MakotoHost;
use crate::makoto_link::LOG_TARGET;
use crate::makoto_peer::{MakotoConnector, helper_connector};
use crate::runtime::ShioriWiring;
use crate::shiori_wiring::{CharsetCandidate, decide_charset, ghost_label, shiori_candidates};

/// 片付けに入ってから、MAKOTO の応答か読み込みを待つ時間。
pub const MAKOTO_TEARDOWN_GRACE: Duration = Duration::from_secs(1);
/// 期限の無い終わり方で、ほかの後始末が済んでから、MAKOTO の降ろしの終わりを待つ時間。
pub const MAKOTO_UNLOAD_LIMIT: Duration = Duration::from_secs(1);

/// `makoto,` が書かれていない側で使う DLL。
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#makoto_2c_30d5_30a1_30a4_30eb_540d:1
const DEFAULT_DLL: &str = "makoto.dll";

/// 鎖のどちら側か。台詞はゴースト側、シェル側の順に通る。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MakotoSide {
    /// ゴーストの `ghost/master`。
    Ghost,
    /// シェルのフォルダ。
    Shell,
}

impl MakotoSide {
    /// 記録の `side` とスレッドの名前に書く語。
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ghost => "ghost",
            Self::Shell => "shell",
        }
    }
}

/// 起こす DLL 1 本の材料。
pub struct LinkPlan {
    /// ゴーストの名前（記録に使う）。
    pub ghost: String,
    /// DLL を置いた側。
    pub side: MakotoSide,
    /// 鎖の中の順番（1 から。記録に使う）。
    pub order: usize,
    /// DLL の名前（記録に使う）。
    pub dll: String,
    /// DLL のパス（読み込みの失敗の記録に使う）。
    pub dll_path: PathBuf,
    /// 最初の文字コードを持つ、この DLL だけの交渉の状態。
    pub negotiator: CharsetNegotiator,
    /// 最初の文字コードを採った鍵（記録に使う）。
    pub charset_source: &'static str,
    /// DLL を読み込む手。
    pub connect: MakotoConnector,
}

/// MAKOTO を待つ時間の上限。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MakotoLimits {
    /// 1 回の往復で応答を待つ時間。
    pub request_timeout: Duration,
    /// 片付けに入ってから、応答か読み込みを待つ時間。
    pub teardown_grace: Duration,
    /// 期限の無い終わり方で、ほかの後始末が済んでから、降ろしの終わりを待つ時間。
    pub unload_limit: Duration,
}

impl MakotoLimits {
    /// 本番の値。応答を待つ時間は、SHIORI の要求と同じ環境変数に従う。
    #[must_use]
    pub fn production() -> Self {
        Self {
            request_timeout: request_timeout_from_env().unwrap_or(Duration::MAX),
            teardown_grace: MAKOTO_TEARDOWN_GRACE,
            unload_limit: MAKOTO_UNLOAD_LIMIT,
        }
    }
}

/// 片側の鎖の材料を作るもと。
pub struct SideSource<'a> {
    /// どちら側か。
    pub side: MakotoSide,
    /// その側のフォルダ（`ghost/master` かシェルのフォルダ）。
    pub dir: &'a Path,
    /// ゴーストの SHIORI の置き場と文字コードの宣言（シェル側でもゴーストのもの）。
    pub shiori: &'a ShioriMount,
    /// 宣言が無いときの文字コード。
    pub default_encoding: DefaultEncoding,
    /// 補助の exe の置き場。
    pub helpers: &'a HelperSet,
    /// 待つ上限。
    pub limits: MakotoLimits,
    /// この側の最初の DLL の、鎖の中の順番（1 から）。
    pub first_order: usize,
}

/// 片側のフォルダから、使う DLL と最初の文字コードを決めて材料を並べる。補助のプロセスは起こさない。
#[must_use]
pub fn plan_side(source: SideSource<'_>) -> Vec<LinkPlan> {
    let SideSource {
        side,
        dir,
        shiori,
        default_encoding,
        helpers,
        limits,
        first_order,
    } = source;
    let decl = read_makoto_decl(dir, default_encoding);
    let mut dlls = decl.files;
    // 有無を調べられないときは在るものとし、読み込みの失敗として記録に残す。
    if dlls.is_empty() && dir.join(DEFAULT_DLL).try_exists().unwrap_or(true) {
        dlls.push(DEFAULT_DLL.to_owned());
    }
    if dlls.is_empty() {
        return Vec::new();
    }

    let ghost = ghost_label(&shiori.dir);
    let [forced, encoding] = shiori_candidates(shiori);
    let own_key = "charset";
    let own = CharsetCandidate {
        key: own_key,
        label: decl.charset.as_deref(),
        forced: false,
    };
    let decision = decide_charset(&[forced, encoding, own], default_encoding);
    // `shiori.` の 2 つの読めない値は、SHIORI の側が同じ起動で記録する。
    if let Some((key, label, reason)) = decision.rejected.iter().find(|r| r.0 == own_key) {
        tracing::warn!(
            target: LOG_TARGET,
            event = "makoto_charset_unresolved",
            ghost = ghost.as_str(),
            side = side.as_str(),
            dll = dlls.join(","),
            key,
            label,
            reason,
            fallback = decision.charset.name(),
            "descript の charset を解決できないので、既定の文字コードで MAKOTO と話す"
        );
    }

    dlls.into_iter()
        .zip(first_order..)
        .map(|(dll, order)| LinkPlan {
            ghost: ghost.clone(),
            side,
            order,
            dll_path: dir.join(&dll),
            negotiator: CharsetNegotiator::new(decision.charset, decision.forced),
            charset_source: decision.source,
            connect: helper_connector(helpers, dir, &dll, limits.request_timeout),
            dll,
        })
        .collect()
}

/// ゴーストの起動での、鎖の作り方。
#[derive(Default)]
pub enum MakotoWiring {
    /// SHIORI を補助のプロセスで動かすときだけ、同じ置き場の補助のプロセスで両側を組む。ほかは 0 本。
    #[default]
    Production,
    /// SHIORI の結線に依らず、渡した置き場と上限で両側を組む。
    Helpers {
        /// 補助の exe の置き場。
        helpers: HelperSet,
        /// 待つ上限。
        limits: MakotoLimits,
    },
    /// 渡した材料で組む（偽の相手を使うテスト）。
    Custom {
        /// 両側の材料。側ごとに、並びの順に鎖へ入る。
        plans: Vec<LinkPlan>,
        /// 待つ上限。
        limits: MakotoLimits,
    },
}

impl MakotoWiring {
    /// 両側の鎖を組み、DLL を起こし始める。読み込みは待たない。
    pub(crate) fn start(
        self,
        shiori: &ShioriWiring,
        mount: &MountModel,
        default_encoding: DefaultEncoding,
    ) -> Arc<MakotoHost> {
        let (plans, limits) = self.plan(shiori, mount, default_encoding);
        let (ghost, shell): (Vec<_>, Vec<_>) = plans
            .into_iter()
            .partition(|plan| plan.side == MakotoSide::Ghost);
        let host = MakotoHost::new(limits);
        for (side, plans) in [(MakotoSide::Ghost, ghost), (MakotoSide::Shell, shell)] {
            host.swap(side, plans)
                .expect("a chain nobody else holds is not torn down");
        }
        host
    }

    /// 両側の材料と上限を決める。補助のプロセスは起こさない。
    fn plan(
        self,
        shiori: &ShioriWiring,
        mount: &MountModel,
        default_encoding: DefaultEncoding,
    ) -> (Vec<LinkPlan>, MakotoLimits) {
        let (helpers, limits) = match (self, shiori) {
            (Self::Custom { plans, limits }, _) => return (plans, limits),
            (Self::Helpers { helpers, limits }, _) => (helpers, limits),
            (Self::Production, ShioriWiring::Helper { helper_dir }) => {
                (HelperSet::in_dir(helper_dir), MakotoLimits::production())
            }
            (Self::Production, ShioriWiring::Custom(_)) => {
                return (Vec::new(), MakotoLimits::production());
            }
        };
        let side = |side, dir, first_order| {
            plan_side(SideSource {
                side,
                dir,
                shiori: &mount.shiori,
                default_encoding,
                helpers: &helpers,
                limits,
                first_order,
            })
        };
        let mut plans = side(MakotoSide::Ghost, &mount.shiori.dir, 1);
        plans.extend(side(MakotoSide::Shell, &mount.shell.dir, plans.len() + 1));
        (plans, limits)
    }
}

#[cfg(test)]
#[path = "makoto_wiring_tests.rs"]
mod makoto_wiring_tests;
