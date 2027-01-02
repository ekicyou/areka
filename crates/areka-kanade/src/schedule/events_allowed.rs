//! 送出を許すイベント名の表。

/// **スケジューラ起源**（[`crate::msg::EventId::Static`]）で送出し得るイベント ID の
/// 確定ホワイトリスト。
///
/// 載る ID は、areka 独自の `OnOSNotification` を除いてすべて**正典（ukadoc）に実在する固定名**で、
/// 実行時に生成される任意名は 1 つも載らない（この性質は表への追加が起きても不変）。
/// `OnTalk`／`OnHour` は emo2 が OnSecondChange 内部で自発生成するため**恒久的に含めない**。
///
/// 選択関連の固定 3 ID（`OnChoiceSelectEx`／`OnChoiceSelect`／`OnChoiceTimeout`）も
/// 正典固定 ID である。一方 `\q[タイトル,OnID]` 由来の**任意名イベント**（emo2 唯一の依存形・
/// menu.pasta:15 実物）は固定 const 表には載らず、[`super::is_allowed_choice_event`] という
/// **出所別の受理規則**で検証する（id 型は [`crate::msg::EventId::Choice`] が
/// 任意名を逐語で運ぶ）。ゆえに本表の恒久禁止（`OnTalk`／`OnHour`）は選択起源へ波及しない
/// （禁止の根拠＝自発生成との二重駆動は、作者が明示的に書いた 1 クリック 1 回の発火に該当しない）。
pub const ALLOWED_EVENT_IDS: &[&str] = &[
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInitialize:1
    "OnInitialize",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnFirstBoot:1
    "OnFirstBoot",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBoot:1
    "OnBoot",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#basewareversion:1
    "basewareversion",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnSecondChange:1
    "OnSecondChange",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnClose:1
    "OnClose",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnCloseAll:1
    "OnCloseAll",
    // shiori の読み直しの 1 語。NOTIFY・Ref0=`reload`。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnDestroy:1
    "OnDestroy",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseMove:1
    "OnMouseMove",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseDoubleClick:1
    "OnMouseDoubleClick",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnChoiceSelectEx:1
    "OnChoiceSelectEx",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnChoiceSelect:1
    "OnChoiceSelect",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnChoiceTimeout:1
    "OnChoiceTimeout",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostChanging:1
    "OnGhostChanging",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostChanged:1
    "OnGhostChanged",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostCalled:1
    "OnGhostCalled",
    // インストール系の 8 語。汎用の入口から送る。送り先を他の
    // ゴーストへ移す場面は作らないので `OnInstallReroute` は載せない。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallBegin:1
    "OnInstallBegin",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallComplete:1
    "OnInstallComplete",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallCompleteEx:1
    "OnInstallCompleteEx",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallCompleteAll:1
    "OnInstallCompleteAll",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallFailure:1
    "OnInstallFailure",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnInstallRefuse:1
    "OnInstallRefuse",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostTermsAccept:1
    "OnGhostTermsAccept",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostTermsDecline:1
    "OnGhostTermsDecline",
    // 投げ込みの 2 語。汎用の入口から送る。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnFileDrop2:1
    "OnFileDrop2",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnDirectoryDrop:1
    "OnDirectoryDrop",
    // ネットワーク更新の 19 語。汎用の入口から送る。`checkonly` の系の
    // `OnUpdateCheck*` 4 語・`OnUpdateResultExplorer`・作る側の `OnUpdatedata*` は載せない。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateProcessExec:1
    "OnUpdateProcessExec",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateBegin:1
    "OnUpdateBegin",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateReady:1
    "OnUpdateReady",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdate.OnDownloadBegin:1
    "OnUpdate.OnDownloadBegin",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdate.OnMD5CompareBegin:1
    "OnUpdate.OnMD5CompareBegin",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdate.OnMD5CompareComplete:1
    "OnUpdate.OnMD5CompareComplete",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdate.OnMD5CompareFailure:1
    "OnUpdate.OnMD5CompareFailure",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateComplete:1
    "OnUpdateComplete",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateFailure:1
    "OnUpdateFailure",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOtherBegin:1
    "OnUpdateOtherBegin",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOtherReady:1
    "OnUpdateOtherReady",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOther.OnDownloadBegin:1
    "OnUpdateOther.OnDownloadBegin",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOther.OnMD5CompareBegin:1
    "OnUpdateOther.OnMD5CompareBegin",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOther.OnMD5CompareComplete:1
    "OnUpdateOther.OnMD5CompareComplete",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOther.OnMD5CompareFailure:1
    "OnUpdateOther.OnMD5CompareFailure",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOtherComplete:1
    "OnUpdateOtherComplete",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateOtherFailure:1
    "OnUpdateOtherFailure",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateResult:1
    "OnUpdateResult",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnUpdateResultEx:1
    "OnUpdateResultEx",
    // シェル・バルーン切替の 3 語。
    // `OnShellChanging` は台詞の切れ目の口の印として、残り 2 語は汎用の入口から送る。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnShellChanging:1
    "OnShellChanging",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnShellChanged:1
    "OnShellChanged",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBalloonChange:1
    "OnBalloonChange",
    // 翻訳の 1 語。SHIORI が返した台詞を
    // 再生の前に、その台詞を返した SHIORI へ送る。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnTranslate:1
    "OnTranslate",
    // ドラッグの 2 語。キャラクター窓を
    // 左ボタンで動かし始めたとき・終えたときに送る。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseDragStart:1
    "OnMouseDragStart",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseDragEnd:1
    "OnMouseDragEnd",
    // バルーンの寿命の 3 語。利用者の
    // 中断の後・読み終えたバルーンを閉じたとき・時間切れで隠れたときに送る。クリックで閉じたことは
    // `OnBalloonClose` だけで知らせ、正典に無い `OnBalloonClick` は載せない。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBalloonBreak:1
    "OnBalloonBreak",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBalloonClose:1
    "OnBalloonClose",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBalloonTimeout:1
    "OnBalloonTimeout",
    // アンカーの 2 語。バルーンの本文の
    // アンカー（`\_a`）が押されたときに送る。`On` で始まる ID の直接の送出は選択肢の任意名と
    // 同じ道（[`is_allowed_choice_event`]）を通るので、表には載らない。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnAnchorSelectEx:1
    "OnAnchorSelectEx",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnAnchorSelect:1
    "OnAnchorSelect",
    // シェル位置初期化の 1 語。右クリックのメニューの
    // 「シェル位置初期化」を選んだときに送る。`\![execute,resetwindowpos]` からは送らない。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnResetWindowPos:1
    "OnResetWindowPos",
    // マウスの解放・クリック・ホイール・出入り・止まりの 10 語。ボタンを放したとき・クリックのとき・ホイールを回したとき・当たり判定
    // やキャラクター窓に出入りしたときに送る。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseUp:1
    "OnMouseUp",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseUpEx:1
    "OnMouseUpEx",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseClick:1
    "OnMouseClick",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseClickEx:1
    "OnMouseClickEx",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseWheel:1
    "OnMouseWheel",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseEnter:1
    "OnMouseEnter",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseLeave:1
    "OnMouseLeave",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseEnterAll:1
    "OnMouseEnterAll",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseLeaveAll:1
    "OnMouseLeaveAll",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseHover:1
    "OnMouseHover",
    // バルーンの選択肢・アンカーの上で止まったときの 2 語。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnChoiceHover:1
    "OnChoiceHover",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnAnchorHover:1
    "OnAnchorHover",
    // シェル・バルーンにかかった倍率の 2 語。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnShellScaling:1
    "OnShellScaling",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBalloonScaling:1
    "OnBalloonScaling",
    // 他のゴーストの呼び出しと出入りの 5 語。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostCalling:1
    "OnGhostCalling",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostCallComplete:1
    "OnGhostCallComplete",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnOtherGhostBooted:1
    "OnOtherGhostBooted",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnOtherGhostClosed:1
    "OnOtherGhostClosed",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnOtherGhostChanged:1
    "OnOtherGhostChanged",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnRaiseOtherFailure:1
    "OnRaiseOtherFailure",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnNotifyOtherFailure:1
    "OnNotifyOtherFailure",
    // 移動の終わりの 1 語。`On` で始まる ID はその ID の名前で送る（表には載らない）。
    // 正典: https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnMoveComplete
    "OnMoveComplete",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnKeyPress:1
    "OnKeyPress",
    // areka 独自の 1 語（正典に無い）。Windows の通知が届いたときに送る。
    "OnOSNotification",
];
