use super::*;
use crate::value::DynamicValue;
use std::rc::Rc;

/// 名前で引く値の表を evaluate として渡す
fn diff(
    mgr: &mut SubscriptionManager,
    values: HashMap<String, EvaluatedValue>,
) -> Vec<(i64, EvaluatedValue)> {
    mgr.diff_and_update(|name| values.get(name).cloned())
}

// =====================================================================
// 購読・採番・冪等性
// =====================================================================

#[test]
fn subscribe_returns_sequential_ids() {
    let mut mgr = SubscriptionManager::new();
    let x_id = mgr.subscribe("x");
    let y_id = mgr.subscribe("y");
    assert_eq!(x_id, 0);
    assert_eq!(y_id, 1);
}

#[test]
fn subscribe_idempotent() {
    let mut mgr = SubscriptionManager::new();
    let id1 = mgr.subscribe("x");
    let id2 = mgr.subscribe("x");
    assert_eq!(id1, id2);
}

#[test]
fn subscribe_and_get_variable_names() {
    let mut mgr = SubscriptionManager::new();
    mgr.subscribe("x");
    mgr.subscribe("y");
    let mut vars = mgr.get_subscribed_variable_names();
    vars.sort();
    assert_eq!(vars, vec!["x", "y"]);
}

#[test]
fn subscribe_before_document() {
    let mut mgr = SubscriptionManager::new();
    let id = mgr.subscribe("x");
    assert_eq!(id, 0);
    let vars = mgr.get_subscribed_variable_names();
    assert_eq!(vars.len(), 1);

    // evaluate 結果なし → 値が存在しないので変化なし
    let changed = diff(&mut mgr, HashMap::new());
    assert!(changed.is_empty());
}

// =====================================================================
// unsubscribe / ライフサイクル
// =====================================================================

#[test]
fn unsubscribe_by_id() {
    let mut mgr = SubscriptionManager::new();
    let x_id = mgr.subscribe("x");
    mgr.subscribe("y");
    mgr.unsubscribe(x_id).unwrap();
    let vars = mgr.get_subscribed_variable_names();
    assert_eq!(vars.len(), 1);
    assert!(vars.contains(&"y".to_string()));
}

#[test]
fn unsubscribe_error_on_invalid_id() {
    let mut mgr = SubscriptionManager::new();
    let result = mgr.unsubscribe(999);
    assert!(matches!(result, Err(RuntimeError::InvalidVariableId(999))));
}

#[test]
fn unsubscribe_error_on_already_unsubscribed() {
    let mut mgr = SubscriptionManager::new();
    let id = mgr.subscribe("x");
    mgr.unsubscribe(id).unwrap();
    let result = mgr.unsubscribe(id);
    assert!(matches!(result, Err(RuntimeError::InvalidVariableId(_))));
}

#[test]
fn resubscribe_after_unsubscribe_gets_new_id() {
    let mut mgr = SubscriptionManager::new();
    let id1 = mgr.subscribe("x");
    assert_eq!(id1, 0);
    mgr.unsubscribe(id1).unwrap();

    let id2 = mgr.subscribe("x");
    assert_eq!(id2, 1);
    assert_ne!(id1, id2);
}

// =====================================================================
// get_variable_name 逆引き
// =====================================================================

#[test]
fn get_variable_name_valid() {
    let mut mgr = SubscriptionManager::new();
    let id = mgr.subscribe("opacity");
    assert_eq!(mgr.get_variable_name(id).unwrap(), "opacity");
}

#[test]
fn get_variable_name_error_after_unsubscribe() {
    let mut mgr = SubscriptionManager::new();
    let id = mgr.subscribe("opacity");
    mgr.unsubscribe(id).unwrap();
    // 解除した id の名前は表から消える
    assert!(matches!(
        mgr.get_variable_name(id),
        Err(RuntimeError::InvalidVariableId(_))
    ));
}

#[test]
fn get_variable_name_error_on_invalid_id() {
    let mgr = SubscriptionManager::new();
    let result = mgr.get_variable_name(999);
    assert!(matches!(result, Err(RuntimeError::InvalidVariableId(999))));
}

// =====================================================================
// 差分検出・凍結値・force_update・convert_names_to_ids
// =====================================================================

#[test]
fn diff_detects_change() {
    let mut mgr = SubscriptionManager::new();
    let x_id = mgr.subscribe("x");

    let mut values = HashMap::new();
    values.insert("x".to_string(), EvaluatedValue::Float(10.0));

    let changed = diff(&mut mgr, values);
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].0, x_id);
    assert_eq!(changed[0].1, EvaluatedValue::Float(10.0));
}

#[test]
fn diff_no_change_returns_empty() {
    let mut mgr = SubscriptionManager::new();
    mgr.subscribe("x");

    let mut values = HashMap::new();
    values.insert("x".to_string(), EvaluatedValue::Float(10.0));

    diff(&mut mgr, values.clone());

    // 同じ値なので変化なし
    let changed = diff(&mut mgr, values);
    assert!(changed.is_empty());
}

#[test]
fn force_update_last_values_for_conclude() {
    let mut mgr = SubscriptionManager::new();
    let x_id = mgr.subscribe("x");

    let mut values = HashMap::new();
    values.insert("x".to_string(), EvaluatedValue::Float(50.0));
    diff(&mut mgr, values);

    // Conclude: 最終値で force_update
    let mut final_values = HashMap::new();
    final_values.insert(x_id, EvaluatedValue::Float(100.0));
    mgr.force_update_last_values(&final_values);

    // 次回 update: evaluate 結果なし → 凍結値(100.0) vs 前回配信(50.0) → 差分あり
    let changed = diff(&mut mgr, HashMap::new());
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].0, x_id);
    assert_eq!(changed[0].1, EvaluatedValue::Float(100.0));
}

#[test]
fn frozen_variable_persists() {
    let mut mgr = SubscriptionManager::new();
    mgr.subscribe("x");

    let mut values = HashMap::new();
    values.insert("x".to_string(), EvaluatedValue::Float(50.0));
    diff(&mut mgr, values);

    // 2回目: evaluate 結果なし → 凍結値(50.0) vs 前回配信(50.0) → 変化なし
    let changed = diff(&mut mgr, HashMap::new());
    assert!(changed.is_empty());
}

#[test]
fn frozen_value_preserved_after_unrelated_update() {
    let mut mgr = SubscriptionManager::new();
    let x_id = mgr.subscribe("x");
    let y_id = mgr.subscribe("y");

    let mut values = HashMap::new();
    values.insert("x".to_string(), EvaluatedValue::Float(10.0));
    values.insert("y".to_string(), EvaluatedValue::Float(20.0));
    diff(&mut mgr, values);

    // y のみ変更、x は evaluate 結果なし → x の凍結値が消えないこと
    let mut values = HashMap::new();
    values.insert("y".to_string(), EvaluatedValue::Float(30.0));
    let changed = diff(&mut mgr, values);

    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].0, y_id);
    assert_eq!(changed[0].1, EvaluatedValue::Float(30.0));

    // x の凍結値が保持されていることを force_update で確かめる
    let mut force_vals = HashMap::new();
    force_vals.insert(x_id, EvaluatedValue::Float(99.0));
    mgr.force_update_last_values(&force_vals);

    let changed = diff(&mut mgr, HashMap::new());
    let x_change = changed.iter().find(|(id, _)| *id == x_id);
    assert!(x_change.is_some());
    assert_eq!(x_change.unwrap().1, EvaluatedValue::Float(99.0));
}

#[test]
fn convert_names_to_ids_basic() {
    let mut mgr = SubscriptionManager::new();
    let x_id = mgr.subscribe("x");
    let _y_id = mgr.subscribe("y");

    let mut name_values = HashMap::new();
    name_values.insert("x".to_string(), EvaluatedValue::Float(10.0));
    name_values.insert("z".to_string(), EvaluatedValue::Float(30.0)); // 未購読

    let id_values = mgr.convert_names_to_ids(&name_values);
    assert_eq!(id_values.len(), 1);
    assert_eq!(id_values[&x_id], EvaluatedValue::Float(10.0));
}

#[test]
fn force_update_ignores_unsubscribed_id() {
    let mut mgr = SubscriptionManager::new();
    let x_id = mgr.subscribe("x");
    mgr.unsubscribe(x_id).unwrap();

    let mut vals = HashMap::new();
    vals.insert(x_id, EvaluatedValue::Float(1.0));
    mgr.force_update_last_values(&vals);

    // 凍結値が無いので差分配信も起きない
    let changed = diff(&mut mgr, HashMap::new());
    assert!(changed.is_empty());
}

#[test]
fn convert_names_to_ids_excludes_unsubscribed_name() {
    let mut mgr = SubscriptionManager::new();
    let x_id = mgr.subscribe("x");
    let y_id = mgr.subscribe("y");
    mgr.unsubscribe(x_id).unwrap();

    let mut name_values = HashMap::new();
    name_values.insert("x".to_string(), EvaluatedValue::Float(10.0));
    name_values.insert("y".to_string(), EvaluatedValue::Float(20.0));

    let id_values = mgr.convert_names_to_ids(&name_values);
    assert_eq!(id_values.len(), 1);
    assert_eq!(id_values[&y_id], EvaluatedValue::Float(20.0));
}

#[test]
fn diff_and_update_ignores_values_for_unsubscribed_names() {
    let mut mgr = SubscriptionManager::new();
    let x_id = mgr.subscribe("x");
    let y_id = mgr.subscribe("y");
    mgr.unsubscribe(x_id).unwrap();

    let mut values = HashMap::new();
    values.insert("x".to_string(), EvaluatedValue::Float(10.0));
    values.insert("y".to_string(), EvaluatedValue::Float(20.0));

    let changed = diff(&mut mgr, values);
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].0, y_id);
}

#[test]
fn object_ptr_eq_comparison() {
    let mut mgr = SubscriptionManager::new();
    let obj_id = mgr.subscribe("obj");

    let rc1 = Rc::new(DynamicValue::String("hello".to_string()));

    let mut values = HashMap::new();
    values.insert("obj".to_string(), EvaluatedValue::Object(rc1.clone()));
    let changed = diff(&mut mgr, values);
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].0, obj_id);

    // 同じ Rc なので変化なし
    let mut values = HashMap::new();
    values.insert("obj".to_string(), EvaluatedValue::Object(rc1.clone()));
    let changed = diff(&mut mgr, values);
    assert!(changed.is_empty());

    // 内容が同一でも別の Rc は変化あり
    let rc2 = Rc::new(DynamicValue::String("hello".to_string()));
    let mut values = HashMap::new();
    values.insert("obj".to_string(), EvaluatedValue::Object(rc2));
    let changed = diff(&mut mgr, values);
    assert_eq!(changed.len(), 1);
}

// 解除しても名前の表が増え続けない
#[test]
fn unsubscribe_forgets_name() {
    let mut mgr = SubscriptionManager::new();
    mgr.subscribe("keep");
    for _ in 0..3 {
        let id = mgr.subscribe("x");
        mgr.unsubscribe(id).unwrap();
    }
    assert_eq!(mgr.id_to_name.len(), 1);
}

// =====================================================================
// 持つ値の表
// =====================================================================

#[test]
fn held_value_written_and_read_for_unsubscribed_variable() {
    let mut mgr = SubscriptionManager::new();
    assert_eq!(mgr.held_value("x"), None);
    mgr.record_value("x", EvaluatedValue::Float(1.0));
    assert_eq!(mgr.held_value("x"), Some(&EvaluatedValue::Float(1.0)));
    mgr.record_value("x", EvaluatedValue::Float(2.0));
    assert_eq!(mgr.held_value("x"), Some(&EvaluatedValue::Float(2.0)));
}

#[test]
fn held_values_survive_unsubscribe() {
    let mut mgr = SubscriptionManager::new();
    let id = mgr.subscribe("x");
    mgr.record_values(&HashMap::from([(
        "x".to_string(),
        EvaluatedValue::Integer(7),
    )]));
    mgr.unsubscribe(id).unwrap();
    assert_eq!(mgr.held_value("x"), Some(&EvaluatedValue::Integer(7)));
}

#[test]
fn record_values_writes_frozen_value_of_subscribed_variable() {
    let mut mgr = SubscriptionManager::new();
    mgr.subscribe("x");
    mgr.record_values(&HashMap::from([
        ("x".to_string(), EvaluatedValue::Float(3.0)),
        ("y".to_string(), EvaluatedValue::Float(4.0)),
    ]));
    assert_eq!(mgr.held_value("y"), Some(&EvaluatedValue::Float(4.0)));
    let changed = mgr.diff_and_update(|_| None);
    assert_eq!(changed, vec![(0, EvaluatedValue::Float(3.0))]);
}

#[test]
fn record_value_writes_frozen_value_of_subscribed_variable() {
    let mut mgr = SubscriptionManager::new();
    mgr.subscribe("x");
    mgr.record_value("x", EvaluatedValue::Float(5.0));
    let changed = mgr.diff_and_update(|_| None);
    assert_eq!(changed, vec![(0, EvaluatedValue::Float(5.0))]);
}
