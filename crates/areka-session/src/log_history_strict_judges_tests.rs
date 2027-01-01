//! 文書（`doc/ssp-mcp/areka-tools.md`）の表のとおりに、strict の再生がエラーログの記録を残すこと。
//!
//! 再生の組み立てと記録の読みは `strict_replay_test_support.rs` にある。

mod doc_tables {
    use std::collections::BTreeSet;

    use areka_sakura::strict::{DetectionPoint, RECORD_TARGET};

    use crate::log_history::{FieldText, TARGET_ERROR};
    use crate::strict_replay_test_support::{Rec, replay};

    const DOC: &str = include_str!("../../../doc/ssp-mcp/areka-tools.md");
    /// 今のサーフェスに在る箱（名前の形の `\b` の「出ない台本」）。
    const PRESENT_BOX: &str = r"\b[a]";
    /// 今のシェルの別名の表に在る名前（7 行目の「出ない台本」）。
    const PRESENT_ALIAS: &str = r"\s[笑顔]";

    /// 印の対の間の表の行（見出しと区切りの 2 行を除く）を欄に割る。
    fn table(marker: &str) -> Vec<Vec<String>> {
        let begin = format!("<!-- {marker}:begin -->");
        let end = format!("<!-- {marker}:end -->");
        let (_, rest) = DOC.split_once(&begin).expect("始めの印");
        let (body, _) = rest.split_once(&end).expect("終わりの印");
        body.lines()
            .map(str::trim)
            .filter(|l| l.starts_with('|'))
            .skip(2)
            .map(|l| {
                l.trim_matches('|')
                    .split('|')
                    .map(|c| c.trim().to_string())
                    .collect()
            })
            .collect()
    }

    /// 欄の中の `…` の綴りを全部。
    fn spans(cell: &str) -> Vec<String> {
        cell.split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_string)
            .collect()
    }

    fn unquote(cell: &str) -> String {
        cell.trim_matches('`').to_string()
    }

    /// 台本を strict で再生し、残った strict の記録を順に返す（記録の捕捉だけをここで包む）。
    fn play(script: &str) -> Vec<Rec> {
        let ((), events) = log_capture_kit::capture(|| replay(script));
        events
            .iter()
            .filter_map(|ev| {
                let fields = ev.fields.iter().map(|(name, v)| FieldText {
                    name,
                    debug: &v.debug,
                    raw: v.str_raw.as_deref(),
                });
                Rec::read(script, ev.level, &ev.target, fields)
            })
            .collect()
    }

    /// 記録の target はエラーログの target（`get_log` の `log_type=error` で読める）。
    #[test]
    fn record_target_is_the_error_log_target() {
        assert_eq!(RECORD_TARGET, TARGET_ERROR);
    }

    /// スタイルシートの大きさの 9 語は strict の記録を残さない。
    #[test]
    fn stylesheet_size_keywords_replay_without_a_record() {
        for word in [
            "xx-small", "x-small", "small", "medium", "large", "x-large", "xx-large", "larger",
            "smaller",
        ] {
            let script = format!(r"\f[height,{word}]a\e");
            assert_eq!(play(&script), [], "{word}");
        }
    }

    /// ⑶ の 22 行: 「出る台本」で文書の種類と文面の記録が 1 件残り、「出ない台本」で残らない。
    #[test]
    fn diagnostic_rows_replay_as_the_document_says() {
        // （種類, 場合, 文面）。
        let kinds: Vec<(String, String, String)> = table("diagnostic-kinds")
            .into_iter()
            .map(|c| (unquote(&c[0]), c[1].clone(), unquote(&c[2])))
            .collect();
        assert_eq!(kinds.len(), 16, "種類と文面の表の行数");
        // 文面が 2 つ以上ある種類の行が引く「場合」（行の番号 → 種類の表の「場合」の欄）。
        let case_of = |row: usize| match row {
            9 => "閉じていない",
            10 | 11 => "既定の値へ落とす",
            12 => "areka がまだ対応していない",
            14 => "閉じが無い",
            15 => "開いている間の新しい開き",
            16 => "開いていない所の閉じ",
            17 => "出せない文字の番号",
            18 => "パラレルの流れで効かないタグ",
            19 => "効かない位置のパラレルの印",
            20 => "パラレルの区間の中の開く印",
            21 => "パラレルの区間の外の閉じる印",
            22 => "読めないパラレルの印",
            _ => "—",
        };
        let rows = table("diagnostic-rows");
        for c in &rows {
            let row: usize = c[0].parse().expect("行の番号");
            let kind = unquote(&c[1]);
            let candidates: Vec<&(String, String, String)> =
                kinds.iter().filter(|(k, _, _)| *k == kind).collect();
            let message = match candidates.as_slice() {
                [only] => &only.2,
                many => {
                    &many
                        .iter()
                        .find(|(_, case, _)| case == case_of(row))
                        .unwrap_or_else(|| panic!("{row} 行目の場合が種類の表に無い"))
                        .2
                }
            };
            let red = spans(&c[3]);
            let mut green: Vec<String> = spans(&c[4])
                .into_iter()
                // 名前の形の `\b` は、再生では今のサーフェスに在る箱の名前で確かめる（⑺）。
                .map(|s| {
                    if s == r"\b[名前]" {
                        PRESENT_BOX.into()
                    } else {
                        s
                    }
                })
                .collect();
            if green.is_empty() {
                assert_eq!(c[4], "表に在る名前", "{row} 行目の「出ない台本」");
                green.push(PRESENT_ALIAS.into());
            }
            assert!(!red.is_empty(), "{row} 行目に「出る台本」が無い");
            for script in &red {
                let got = play(script);
                assert_eq!(got.len(), 1, "{row} 行目 {script}: {got:?}");
                assert_eq!(
                    (got[0].kind.as_str(), got[0].message.as_str()),
                    (kind.as_str(), message.as_str()),
                    "{row} 行目 {script}"
                );
            }
            for script in &green {
                assert_eq!(play(script), [], "{row} 行目 {script}");
            }
        }
        assert_eq!(rows.len(), 22, "⑶ の行数");
    }

    /// 検出点の表: 列挙の名前の集まりと「点」の列が同じで数も同じ。各行の赤の台本でその点の記録が
    /// ちょうど 1 件、緑の台本で 0 件。
    #[test]
    fn detection_point_table_matches_the_enumeration() {
        let rows = table("strict-points");
        let doc: BTreeSet<String> = rows.iter().map(|c| c[0].clone()).collect();
        let code: BTreeSet<String> = DetectionPoint::ALL
            .iter()
            .map(|p| p.name().to_string())
            .collect();
        assert_eq!(doc, code, "点の名前の集まり");
        assert_eq!(rows.len(), DetectionPoint::ALL.len(), "行の数");
        for c in &rows {
            let point = &c[0];
            let red = match spans(&c[4]).as_slice() {
                [red] => red.clone(),
                other => panic!("{point} の赤の台本は 1 つ: {other:?}"),
            };
            let green = match spans(&c[5]).as_slice() {
                [green] => green.clone(),
                [] => {
                    assert_eq!(c[5], "今のサーフェスに在る箱の名前", "{point} の緑の台本");
                    PRESENT_BOX.into()
                }
                other => panic!("{point} の緑の台本は 1 つ: {other:?}"),
            };
            let got = play(&red);
            let hits = got.iter().filter(|r| &r.point == point).count();
            assert_eq!(hits, 1, "{point} の赤の台本 {red}: {got:?}");
            assert_eq!(play(&green), [], "{point} の緑の台本 {green}");
        }
    }
}
