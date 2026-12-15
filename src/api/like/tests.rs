use super::payload;
use crate::Query;

#[test]
fn omitted_like_and_both_boolean_spellings_preserve_intent() {
    let query = Query::new().param("id", "42");
    assert_eq!(payload(&query).unwrap()["like"], true);
    for (value, expected) in [("true", true), ("1", true), ("false", false), ("0", false)] {
        let data = payload(&query.clone().param("like", value)).unwrap();
        assert_eq!(data["like"], expected, "like={value}");
    }
}
