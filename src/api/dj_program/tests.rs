use super::payload;
use crate::Query;

#[test]
fn program_order_defaults_to_descending_and_accepts_both_boolean_spellings() {
    let query = Query::new().param("rid", "42");
    assert_eq!(payload(&query).unwrap()["asc"], false);
    for (value, expected) in [("true", true), ("1", true), ("false", false), ("0", false)] {
        let data = payload(&query.clone().param("asc", value)).unwrap();
        assert_eq!(data["asc"], expected, "asc={value}");
    }
}
