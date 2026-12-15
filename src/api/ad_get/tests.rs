use super::extract_req_id;
use serde_json::Value;

#[test]
fn object_values_uses_the_wire_order_for_named_slots() {
    for (json, expected) in [
        (
            r#"{"zeta":{"reqId":"first"},"alpha":{"reqId":"second"}}"#,
            "first",
        ),
        (
            r#"{"alpha":{"reqId":"second"},"zeta":{"reqId":"first"}}"#,
            "second",
        ),
        (
            r#"{"400002_1":{"adExtMap":"{\"req_id\":\"wire\"}"},"400002_0":{"reqId":"sorted"}}"#,
            "wire",
        ),
        (r#"{"zeta":{},"alpha":{"reqId":"later"}}"#, ""),
        (
            r#"[{"adLogId":{"requestId":"first"}},{"reqId":"second"}]"#,
            "first",
        ),
        ("{}", ""),
        ("[]", ""),
    ] {
        let ads: Value = serde_json::from_str(json).unwrap();
        assert_eq!(extract_req_id(&ads), expected, "{json}");
    }
}

#[test]
fn only_canonical_javascript_array_indexes_precede_named_keys() {
    for (json, expected) in [
        (
            r#"{"z":{"reqId":"z"},"10":{"reqId":"ten"},"2":{"reqId":"two"}}"#,
            "two",
        ),
        (
            r#"{"a":{"reqId":"a"},"1":{"reqId":"one"},"0":{"reqId":"zero"}}"#,
            "zero",
        ),
        (
            r#"{"z":{"reqId":"z"},"4294967294":{"reqId":"last index"}}"#,
            "last index",
        ),
        (
            r#"{"z":{"reqId":"z"},"01":{},"+1":{},"-0":{},"1.0":{},"4294967295":{},"4294967296":{}}"#,
            "z",
        ),
    ] {
        let ads: Value = serde_json::from_slice(json.as_bytes()).unwrap();
        assert_eq!(extract_req_id(&ads), expected, "{json}");
    }
}
