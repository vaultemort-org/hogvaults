use crate::utils::{api_error::ApiError, test_support::*, vaultemort_adapter};

mod member_id {
    use super::*;

    #[test]
    fn it_rejects_malformed_tokens() {
        let error = rejection(vaultemort_adapter::member_id("bad-token"));
        assert!(matches!(error, ApiError::BadRequest(_)));
    }
}
