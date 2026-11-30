use std::collections::HashMap;

use opal_core::eval::{mrr, ndcg_at, recall_at, regressed};

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

fn gains(v: &[(&str, u8)]) -> HashMap<String, u8> {
    v.iter().map(|(k, g)| (k.to_string(), *g)).collect()
}

#[test]
fn ndcg_perfect_is_one() {
    let g = gains(&[("a", 2), ("b", 1)]);
    assert!((ndcg_at(10, &s(&["a", "b", "c"]), &g) - 1.0).abs() < 1e-9);
}

#[test]
fn ndcg_hand_computed() {
    // ranked gains [2,0,1] vs ideal [2,1,0]: dcg = 3/1 + 0 + 1/2 = 3.5; idcg = 3 + 1/log2(3) = 3.63093
    let g = gains(&[("a", 2), ("c", 1)]);
    assert!((ndcg_at(10, &s(&["a", "b", "c"]), &g) - 0.9639).abs() < 1e-4);
}

#[test]
fn recall_and_mrr_hand_computed() {
    let g = gains(&[("x", 1), ("y", 2), ("z", 0)]);
    let ranked = s(&["a", "y", "b", "x"]);
    assert!((recall_at(2, &ranked, &g) - 0.5).abs() < 1e-9);
    assert!((recall_at(20, &ranked, &g) - 1.0).abs() < 1e-9);
    assert!((mrr(&ranked, &g) - 0.5).abs() < 1e-9);
}

#[test]
fn regression_exit_code() {
    assert!(regressed(0.67, 0.70));
    assert!(!regressed(0.69, 0.70));
}
