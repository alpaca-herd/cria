use super::payload;
use crate::Query;
use serde_json::json;

#[test]
fn event_comment_uses_complete_thread_even_with_a_conflicting_id() {
    let event = Query::new()
        .param("cid", "37")
        .param("type", "6")
        .param("threadId", "A_EV_2_63_98");
    for query in [event.clone(), event.param("id", "42")] {
        assert_eq!(
            payload(&query).unwrap(),
            json!({ "threadId": "A_EV_2_63_98", "commentId": "37" })
        );
    }
}

#[test]
fn other_resources_ignore_an_event_thread_override() {
    for (kind, expected) in [
        ("0", "R_SO_4_42"),
        ("1", "R_MV_5_42"),
        ("2", "A_PL_0_42"),
        ("3", "R_AL_3_42"),
        ("4", "A_DJ_1_42"),
        ("5", "R_VI_62_42"),
        ("7", "A_DR_14_42"),
    ] {
        let query = Query::new()
            .param("id", "42")
            .param("cid", "37")
            .param("type", kind)
            .param("threadId", "A_EV_2_63_98");
        assert_eq!(payload(&query).unwrap()["threadId"], expected);
    }
}
