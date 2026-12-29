use std::sync::{Arc, Mutex};

use areka_ghost::sink::{BootCueSink, BootKey};
use dola::cue::{CueSink, TalkCue};

use super::ScriptCueSinks;

type Log = Arc<Mutex<Vec<(&'static str, BootKey)>>>;

struct Probe(&'static str, Log);

impl CueSink for Probe {
    fn emit(&mut self, _cue: TalkCue) {}
}

impl BootCueSink for Probe {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Probe(self.0, self.1.clone()))
    }

    fn bind_boot(&mut self, boot: BootKey) {
        self.1.lock().unwrap().push((self.0, boot));
    }
}

#[test]
fn no_registration_gives_an_empty_list() {
    assert!(ScriptCueSinks::default().for_boot(BootKey(1)).is_empty());
}

#[test]
fn each_boot_copies_in_registration_order_and_hands_over_the_key() {
    let log = Log::default();
    let mut sinks = ScriptCueSinks::default();
    sinks.register(Box::new(Probe("first", log.clone())));
    sinks.register(Box::new(Probe("second", log.clone())));

    assert_eq!(sinks.for_boot(BootKey(1)).len(), 2);
    assert_eq!(sinks.for_boot(BootKey(2)).len(), 2);

    assert_eq!(
        *log.lock().unwrap(),
        [
            ("first", BootKey(1)),
            ("second", BootKey(1)),
            ("first", BootKey(2)),
            ("second", BootKey(2)),
        ]
    );
}
