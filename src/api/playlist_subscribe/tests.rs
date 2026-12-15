use super::action;
use crate::Query;

#[test]
fn playlist_unsubscribe_accepts_both_the_player_and_documented_values() {
    for (t, expected) in [
        ("1", "subscribe"),
        ("0", "unsubscribe"),
        ("2", "unsubscribe"),
    ] {
        assert_eq!(action(&Query::new().param("t", t)).unwrap(), expected);
    }
}
