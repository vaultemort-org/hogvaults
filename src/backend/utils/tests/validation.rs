use crate::utils::{api_error::ApiError, test_support::*, validation};

mod member_id {
    use super::*;

    #[test]
    fn it_accepts_64_lowercase_hex_and_rejects_invalid_ids() {
        let valid = "a".repeat(64);
        validation::member_id(&valid).unwrap();

        let short = rejection(validation::member_id("abcd"));
        assert!(matches!(short, ApiError::BadRequest(_)));

        let upper = rejection(validation::member_id(&"A".repeat(64)));
        assert!(matches!(upper, ApiError::BadRequest(_)));
    }
}

mod token_parts {
    use super::*;

    #[test]
    fn it_extracts_root_and_topic() {
        let volume = volume();
        let parts: Vec<&str> = volume.root_token.split('.').collect();

        assert_eq!(validation::token_root(&volume.root_token), parts[0]);
        assert_eq!(
            validation::token_topic(&volume.root_token),
            parts[parts.len() - 2]
        );
    }
}

mod token_member_id {
    use super::*;

    #[test]
    fn it_rejects_malformed_tokens() {
        let error = rejection(validation::token_member_id("bad-token"));

        assert!(matches!(error, ApiError::BadRequest(_)));
    }
}
