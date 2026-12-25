//! ほかの窓の口（[`OtherWindowPort`]）の偽物と、その裏の偽の OS。

use std::cell::RefCell;
use std::rc::Rc;

use wintf::ecs::RectI;
use wintf::ecs::window::{
    LookRequest, Notices, OtherWindowPort, WatchError, WatchPlan, WindowFacts, WindowId, WindowView,
};

pub const OWN_PROCESS: u32 = 10;
const APP_PROCESS: u32 = 20;

/// 偽の OS に起きる変化。
pub type Step = fn(&mut Os);

/// 偽の OS。窓は手前から奥の順。
#[derive(Default)]
pub struct Os {
    pub windows: Vec<WindowFacts>,
    /// 子の窓（トップレベルの列に入らない）。
    pub children: Vec<WindowFacts>,
    pub foreground: Option<WindowId>,
    pub raised: Notices,
    pub plan: WatchPlan,
    pub calls: Vec<&'static str>,
    /// 新しい登録を断る理由。断っても前の登録は残る。解くだけの計画は断らない。
    pub refuse: Option<WatchError>,
    /// 次からの読みの最中に 1 つずつ起きる変化。
    pub while_looking: Vec<Step>,
    /// 次からの登録の最中に 1 つずつ起きる変化。
    pub while_watching: Vec<Step>,
}

impl Os {
    pub fn window(&mut self, id: WindowId) -> &mut WindowFacts {
        self.windows
            .iter_mut()
            .chain(&mut self.children)
            .find(|facts| facts.id == id)
            .expect("偽の OS に無い窓")
    }

    pub fn move_to(&mut self, id: WindowId, left: i32) {
        self.window(id).frame = Some(frame_at(left));
    }

    pub fn close(&mut self, id: WindowId) {
        self.windows.retain(|facts| facts.id != id);
    }

    fn takes(steps: &mut Vec<Step>) -> Option<Step> {
        (!steps.is_empty()).then(|| steps.remove(0))
    }
}

/// 偽の OS を読む口。
pub struct FakePort(pub Rc<RefCell<Os>>);

impl OtherWindowPort for FakePort {
    fn look(&self, request: LookRequest<'_>) -> WindowView {
        let mut os = self.0.borrow_mut();
        os.calls.push("look");
        let mut ids = Vec::new();
        if request.titles {
            ids.extend(os.windows.iter().filter(|w| w.visible).map(|w| w.id));
        }
        ids.extend(os.foreground);
        ids.extend(request.ids);
        let mut windows: Vec<WindowFacts> = Vec::new();
        for id in ids {
            let found = os.windows.iter().chain(&os.children).find(|w| w.id == id);
            if let Some(facts) = found
                && windows.iter().all(|seen| seen.id != id)
            {
                let mut facts = facts.clone();
                facts.title = facts.title.filter(|_| request.titles);
                windows.push(facts);
            }
        }
        let view = WindowView {
            own_process: OWN_PROCESS,
            foreground: os.foreground,
            windows,
        };
        if let Some(step) = Os::takes(&mut os.while_looking) {
            step(&mut os);
        }
        view
    }

    fn watch(&mut self, plan: &WatchPlan) -> Result<bool, WatchError> {
        let mut os = self.0.borrow_mut();
        os.calls.push("watch");
        let added = plan.foreground && !os.plan.foreground
            || plan.any_window && !os.plan.any_window
            || plan.windows.iter().any(|id| !os.plan.windows.contains(id));
        if let Some(error) = os.refuse.filter(|_| added) {
            return Err(error);
        }
        os.plan = plan.clone();
        if let Some(step) = Os::takes(&mut os.while_watching) {
            step(&mut os);
        }
        Ok(added)
    }

    fn take_notice(&self) -> Notices {
        let mut os = self.0.borrow_mut();
        os.calls.push("notice");
        std::mem::take(&mut os.raised)
    }
}

/// 左端が `left` の、幅も高さも 600 の枠。
pub fn frame_at(left: i32) -> RectI {
    RectI {
        left,
        top: 300,
        right: left + 600,
        bottom: 900,
    }
}

/// ほかのアプリの、座れる窓。
pub fn app(id: WindowId, left: i32, title: &str) -> WindowFacts {
    WindowFacts {
        id,
        process: APP_PROCESS,
        owned: false,
        visible: true,
        minimized: false,
        captioned: false,
        cloaked: false,
        frame: Some(frame_at(left)),
        class: "App".to_owned(),
        exe: None,
        title: Some(title.to_owned()),
    }
}
