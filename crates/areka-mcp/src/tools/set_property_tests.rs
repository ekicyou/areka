//! `set_property` の入口の決定論テスト（定義・層の名前）。

use super::*;
use crate::tools::spec_from_definition;

#[test]
fn definition_has_four_properties_and_two_required() {
    let spec = spec_from_definition(DEFINITION).expect("定義が読める");
    assert_eq!(spec.name, "set_property");
    let props = spec.input_schema["properties"].as_object().unwrap();
    let mut names: Vec<_> = props.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["ghost_name", "layer", "property_name", "value"]);
    assert_eq!(
        spec.input_schema["required"],
        serde_json::json!(["property_name", "value"])
    );
}

#[test]
fn layer_enum_matches_layer_names_in_order() {
    let spec = spec_from_definition(DEFINITION).expect("定義が読める");
    let expected: Vec<_> = [Layer::App, Layer::Ghost, Layer::Shell, Layer::Balloon]
        .iter()
        .map(|l| l.as_str())
        .collect();
    let actual: Vec<_> = spec.input_schema["properties"]["layer"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(actual, expected);
    assert_eq!(expected, ["app", "ghost", "shell", "balloon"]);
}

#[test]
fn shared_field_descriptions_match_get_property() {
    let set = spec_from_definition(DEFINITION).unwrap();
    let get = spec_from_definition(super::super::get_property::DEFINITION).unwrap();
    for key in ["property_name", "ghost_name"] {
        assert_eq!(
            set.input_schema["properties"][key]["description"],
            get.input_schema["properties"][key]["description"]
        );
    }
}

#[test]
fn description_states_the_four_points() {
    let spec = spec_from_definition(DEFINITION).unwrap();
    let d = spec.description.expect("説明がある");
    for word in ["own tool", "by name", "error", "get_property"] {
        assert!(d.contains(word), "{word} が無い: {d}");
    }
}

#[test]
fn summary_ja_has_no_html_special_characters() {
    assert!(!SUMMARY_JA.contains(['<', '>', '&']));
}
