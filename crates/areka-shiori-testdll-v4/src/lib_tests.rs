use std::sync::Mutex;

use shiori4::{
    SHIORI_200_OK, SHIORI_204_NO_CONTENT, SHIORI_ABI_VERSION, SHIORI_ABI_VERSION_3,
    SHIORI_LOG_INFO, ShioriApi, ShioriHost, ShioriHostBox, ShioriResponse, ShioriStatus,
};

use super::*;

#[test]
fn name_switch_follows_the_stem_suffix() {
    assert_eq!(NameSwitch::of("shiori_v4"), NameSwitch::Plain);
    assert_eq!(NameSwitch::of("shiori_v4.x64"), NameSwitch::Plain);
    assert_eq!(NameSwitch::of("shiori_v4_v3"), NameSwitch::V3Only);
    assert_eq!(NameSwitch::of("SHIORI_V4_V3"), NameSwitch::V3Only);
    assert_eq!(NameSwitch::of("shiori_v4_loadfail"), NameSwitch::LoadFail);
    assert_eq!(NameSwitch::of("shiori_v4_LoadFail"), NameSwitch::LoadFail);
    assert_eq!(
        NameSwitch::of("shiori_v4_v3_loadfail"),
        NameSwitch::V3LoadFail
    );
    assert_eq!(NameSwitch::of("shiori_v3x"), NameSwitch::Plain);
    assert_eq!(NameSwitch::of(""), NameSwitch::Plain);
}

#[test]
fn v4_table_is_withheld_only_for_the_v3_names() {
    assert!(NameSwitch::Plain.offers_v4());
    assert!(NameSwitch::LoadFail.offers_v4());
    assert!(!NameSwitch::V3Only.offers_v4());
    assert!(!NameSwitch::V3LoadFail.offers_v4());
}

#[test]
fn exported_entry_offers_both_tables_under_a_plain_name() {
    let v4 = shiori_get_api(SHIORI_ABI_VERSION);
    let v3 = shiori_get_api(SHIORI_ABI_VERSION_3);
    assert!(!v4.is_null());
    assert!(!v3.is_null());
    assert!(shiori_get_api(5).is_null());
}

#[test]
fn query_value_escapes_line_breaks() {
    assert_eq!(
        query_value(200, b"Value: a\r\nX: b\r\n"),
        r"200 Value: a\r\nX: b\r\n"
    );
    assert_eq!(query_value(400, b""), "400 ");
}

#[derive(Default)]
struct Recorder {
    requests: Mutex<Vec<String>>,
    posts: Mutex<Vec<String>>,
    logs: Mutex<Vec<(i32, String)>>,
}

impl ShioriHost for Recorder {
    fn request(&self, req: &[u8]) -> ShioriResponse {
        self.requests
            .lock()
            .unwrap()
            .push(String::from_utf8_lossy(req).into_owned());
        ShioriResponse::ok("Value: answer\r\n")
    }

    fn post(&self, msg: &[u8]) -> ShioriStatus {
        self.posts
            .lock()
            .unwrap()
            .push(String::from_utf8_lossy(msg).into_owned());
        SHIORI_204_NO_CONTENT
    }

    fn log(&self, level: i32, msg: &str) {
        self.logs.lock().unwrap().push((level, msg.to_owned()));
    }
}

static API: ShioriApi = ShioriApi::new::<Adapter<TestGhost>, { SHIORI_ABI_VERSION }>();
static API_V3: ShioriApi = ShioriApi::new::<Adapter<TestGhost>, { SHIORI_ABI_VERSION_3 }>();

fn get(inst: &mut shiori4::ShioriInstance<'_>, id: &str) -> (ShioriStatus, Vec<u8>) {
    let r = inst.request(id).expect("abi");
    (r.status, r.body.to_vec())
}

#[test]
fn load_logs_one_line_and_asks_the_host_once() {
    let host = ShioriHostBox::new(Recorder::default());
    let inst = API.load(&host, "C:\\ghost\\master\\").expect("load");
    assert_eq!(host.host().requests.lock().unwrap().len(), 1);
    assert_eq!(host.host().logs.lock().unwrap().len(), 1);
    drop(inst);
}

#[test]
fn events_follow_the_table() {
    let host = ShioriHostBox::new(Recorder::default());
    let dir = "C:\\ghost\\master\\";
    let mut inst = API.load(&host, dir).expect("load");

    for id in ["OnBoot", "OnFirstBoot"] {
        let (st, body) = get(&mut inst, &format!("ID: {id}\r\n"));
        assert_eq!(st, SHIORI_200_OK);
        assert_eq!(body, format!("Value: {GREETING}\r\n").into_bytes());
    }
    let (st, body) = get(&mut inst, "ID: OnClose\r\n");
    assert_eq!(
        (st, body),
        (SHIORI_200_OK, format!("Value: {FAREWELL}\r\n").into_bytes())
    );

    let (st, body) = get(&mut inst, "ID: OnTestDir\r\n");
    assert_eq!(
        (st, body),
        (SHIORI_200_OK, format!("Value: {dir}\r\n").into_bytes())
    );

    let (st, body) = get(
        &mut inst,
        "ID: OnTestQuery\r\nReference0: ID: getproperty\r\n",
    );
    assert_eq!(st, SHIORI_200_OK);
    assert_eq!(body, b"Value: 200 Value: answer\\r\\n\r\n".to_vec());
    assert_eq!(
        host.host().requests.lock().unwrap().last().unwrap(),
        "ID: getproperty"
    );

    let (st, _) = get(&mut inst, "ID: OnTestPost\r\nReference0: p1\r\n");
    assert_eq!(st, SHIORI_204_NO_CONTENT);
    assert_eq!(*host.host().posts.lock().unwrap(), ["p1"]);

    let (st, _) = get(&mut inst, "ID: OnTestLog\r\nReference0: hello\r\n");
    assert_eq!(st, SHIORI_204_NO_CONTENT);
    assert_eq!(
        host.host().logs.lock().unwrap().last().unwrap(),
        &(SHIORI_LOG_INFO, "hello".to_owned())
    );

    let (st, body) = get(&mut inst, "ID: OnTestBadUtf8\r\n");
    assert_eq!(st, SHIORI_200_OK);
    assert!(std::str::from_utf8(&body).is_err());

    let (st, body) = get(&mut inst, "ID: OnSecondChange\r\n");
    assert_eq!((st, body.len()), (SHIORI_204_NO_CONTENT, 0));

    assert!(inst.request("ID: OnTestPanic\r\n").is_err());
}

#[test]
fn post_from_thread_reaches_the_host_with_a_log_line() {
    let host = ShioriHostBox::new(Recorder::default());
    let mut inst = API.load(&host, "C:\\g\\").expect("load");
    let logs_before = host.host().logs.lock().unwrap().len();
    let (st, _) = get(&mut inst, "ID: OnTestPostFromThread\r\nReference0: t1\r\n");
    assert_eq!(st, SHIORI_204_NO_CONTENT);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while host.host().logs.lock().unwrap().len() == logs_before {
        assert!(
            std::time::Instant::now() < deadline,
            "thread post did not arrive"
        );
        std::thread::yield_now();
    }
    assert_eq!(*host.host().posts.lock().unwrap(), ["t1"]);
    drop(inst);
}

#[test]
fn two_instances_keep_their_own_dir() {
    let host = ShioriHostBox::new(Recorder::default());
    let mut a = API.load(&host, "C:\\a\\").expect("load a");
    let mut b = API.load(&host, "C:\\b\\").expect("load b");
    assert_eq!(
        get(&mut a, "ID: OnTestDir\r\n").1,
        b"Value: C:\\a\\\r\n".to_vec()
    );
    assert_eq!(
        get(&mut b, "ID: OnTestDir\r\n").1,
        b"Value: C:\\b\\\r\n".to_vec()
    );
}

#[test]
fn v3_mode_answers_without_a_host() {
    let mut inst = API_V3.load_v3("C:\\g\\").expect("load v3");
    let r = inst
        .request("GET SHIORI/3.0\r\nCharset: UTF-8\r\nID: OnBoot\r\n\r\n")
        .expect("abi");
    assert_eq!(
        r.body.as_str().unwrap(),
        format!("SHIORI/3.0 200 OK\r\nCharset: UTF-8\r\nValue: {GREETING}\r\n\r\n")
    );
}

#[test]
fn query_and_post_join_references_with_crlf_between_lines_only() {
    let host = ShioriHostBox::new(Recorder::default());
    let mut inst = API.load(&host, "C:\\g\\").expect("load");
    let req = "ID: OnTestQuery\r\nReference0: GET SHIORI/3.0\r\nReference1: ID: x\r\nReference2: Tag: 7\r\n";
    get(&mut inst, req);
    assert_eq!(
        host.host().requests.lock().unwrap().last().unwrap(),
        "GET SHIORI/3.0\r\nID: x\r\nTag: 7"
    );
    get(&mut inst, &req.replace("OnTestQuery", "OnTestPost"));
    assert_eq!(
        host.host().posts.lock().unwrap().last().unwrap(),
        "GET SHIORI/3.0\r\nID: x\r\nTag: 7"
    );
}

#[test]
fn host_complete_headers_are_copied_to_the_log() {
    let host = ShioriHostBox::new(Recorder::default());
    let mut inst = API.load(&host, "C:\\g\\").expect("load");
    let (st, _) = get(
        &mut inst,
        "ID: OnHostComplete\r\nReference0: 7\r\nReference1: completed\r\n",
    );
    assert_eq!(st, SHIORI_204_NO_CONTENT);
    let logs = host.host().logs.lock().unwrap();
    let (level, line) = logs.last().unwrap();
    assert_eq!(*level, SHIORI_LOG_INFO);
    assert_eq!(
        line,
        "shiori_v4: host complete ID: OnHostComplete | Reference0: 7 | Reference1: completed"
    );
}
