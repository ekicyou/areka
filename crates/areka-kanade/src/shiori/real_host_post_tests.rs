//! 完了の語の定数が上流（`host_protocol`）の綴りと同じであることの固定。

use areka_shiori_client::host_protocol as upstream;

use crate::host_post;

#[test]
fn completion_vocabulary_matches_upstream_spelling() {
    assert_eq!(host_post::COMPLETE_EVENT, upstream::ID_HOST_COMPLETE);
    assert_eq!(host_post::HEADER_TAG, upstream::HEADER_TAG);
    assert_eq!(host_post::HEADER_STATUS, upstream::HEADER_STATUS);
    assert_eq!(host_post::OUTCOME_COMPLETED, upstream::OUTCOME_COMPLETED);
    assert_eq!(
        host_post::OUTCOME_INTERRUPTED,
        upstream::OUTCOME_INTERRUPTED
    );
}
