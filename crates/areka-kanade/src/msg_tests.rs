//! 知らせの型（[`KanadeMsg`]・[`ShioriCall`] ほか）のテスト。

use super::*;
use dola::time::testing::ms;

/// `Send + 'static` を型検査で強制する静的アサーション。
fn assert_send_static<T: Send + 'static>() {}

#[test]
fn kanade_and_shiori_msgs_are_send_static() {
    // 観測可能な完了条件: メッセージ型が Send + 'static な所有データのみで構成される。
    assert_send_static::<KanadeMsg>();
    assert_send_static::<ShioriMsg>();
    assert_send_static::<ShioriCall>();
    assert_send_static::<ShioriOutcome>();
    assert_send_static::<ShioriFailure>();
    assert_send_static::<KanadeConfig>();
    assert_send_static::<CloseReason>();
    assert_send_static::<TimePoint>();
    assert_send_static::<MouseInput>();
    assert_send_static::<MouseEventKind>();
    assert_send_static::<MouseButton>();
    assert_send_static::<EventId>();
    assert_send_static::<ChoiceInput>();
    assert_send_static::<MoveFinished>();
}

/// wire 形（SHIORI へ渡る文字列）は出所カテゴリに依らず逐語であること。
///
/// `EventId` はチョークポイントが出所別の受理規則を適用するためだけの区別であり、
/// SHIORI へ出る文字列は `as_str()`（および `Display`）が与える逐語表現のみである。
#[test]
fn event_id_as_str_is_verbatim_wire_form_for_every_category() {
    assert_eq!(EventId::Static("OnBoot").as_str(), "OnBoot");
    assert_eq!(
        EventId::Static("basewareversion").as_str(),
        "basewareversion"
    );
    assert_eq!(
        EventId::Choice("OnMenuBack".to_string()).as_str(),
        "OnMenuBack"
    );
    // 同一綴りなら出所が違っても wire 形は同一（表現の一字一句同一性）。
    assert_eq!(
        EventId::Choice("OnBoot".to_string()).as_str(),
        EventId::Static("OnBoot").as_str()
    );
    // Display は as_str と一致する（`id.to_string()` の既存呼出面が wire 形を保つ）。
    assert_eq!(EventId::Static("OnClose").to_string(), "OnClose");
    assert_eq!(
        EventId::Choice("OnMenuBack".to_string()).to_string(),
        "OnMenuBack"
    );
    assert_eq!(
        EventId::Sstp(
            "UserDefined".to_string(),
            crate::request_origin::RequestOrigin::MCP_NOTIFY
        )
        .as_str(),
        "UserDefined"
    );
    assert_eq!(
        EventId::Property("PastaShellScale".to_string()).as_str(),
        "PastaShellScale"
    );
    assert_eq!(
        EventId::Translate(crate::request_origin::RequestOrigin::MCP_SEND_TRANSLATE).as_str(),
        "OnTranslate"
    );
}

#[test]
fn close_reason_maps_to_onclose_ref0() {
    assert_eq!(CloseReason::User { scope: 0 }.as_ref_str(), "user");
    assert_eq!(CloseReason::System.as_ref_str(), "system");
}

#[test]
fn close_reason_all_values_keep_one_values_ref0_and_fold_to_one() {
    let cases = [
        (CloseReason::User { scope: 1 }, "user", false),
        (CloseReason::System, "system", false),
        (CloseReason::UserAll { scope: 1 }, "user", true),
        (CloseReason::SystemAll, "system", true),
    ];
    for (r, ref0, all) in cases {
        assert_eq!(r.as_ref_str(), ref0);
        assert_eq!(r.is_all(), all);
        assert!(!r.one().is_all());
        assert_eq!(r.one().as_ref_str(), r.as_ref_str());
    }
    assert!(matches!(
        CloseReason::UserAll { scope: 1 }.one(),
        CloseReason::User { scope: 1 }
    ));
    assert!(matches!(CloseReason::SystemAll.one(), CloseReason::System));
    assert!(matches!(
        CloseReason::User { scope: 1 }.one(),
        CloseReason::User { scope: 1 }
    ));
    assert!(matches!(CloseReason::System.one(), CloseReason::System));
}

/// `KanadeConfig::new`（既定構築経路）が入れる既定値をまとめて固定する。
///
/// 選択肢タイムアウトの既定 30_000 ms 。正典（ukadoc）は数値を
/// 規定していないため areka 裁量で単一の値を定め、対応表へ記録する。追加の欄の既定
/// （true / 0 / 空）は既存の起動の檻を意味論無改変で緑に保つ。
/// 起動の由来はふつうの起動・シェルのフォルダ名はシェル名の写し。
#[test]
fn kanade_config_new_supplies_documented_defaults() {
    let config = KanadeConfig::new("master", "1.0.0");
    assert_eq!(config.shell_name, "master");
    assert_eq!(config.baseware_version, "1.0.0");
    assert_eq!(config.baseware_name, "areka");
    assert_eq!(config.close_talk_deadline, ms(30_000));
    assert_eq!(
        config.choice_timeout_default,
        ms(30_000),
        "choice_timeout_default default must be 30 s (Req 7.8・DD-8)"
    );
    assert!(
        config.first_boot,
        "first_boot default must be true (現行挙動不変)"
    );
    assert_eq!(
        config.vanish_count, 0,
        "vanish_count default must be 0 (OnFirstBoot Ref0)"
    );
    assert!(
        config.boot_record.is_none(),
        "boot_record default must be None (書かない)"
    );
    // script 種別の記録の名は結線側が入れる（既定は空文字）。
    assert_eq!(config.ghost_name, "");
    assert_eq!(config.boot_origin, crate::change::BootOrigin::Plain);
    assert_eq!(config.shell_folder, "master");
    assert!(config.choice_wake.is_none());
    assert!(std::ptr::eq(config.online, &crate::online::PROCESS));
}
