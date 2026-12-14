use crate::utils::{api_error::ApiError, test_support::volume, validation};

mod token {
    use super::*;

    mod when_the_token_is_missing {
        use super::*;

        #[test]
        fn it_returns_none() {
            assert_eq!(validation::token(None), Ok(None));
        }
    }

    mod when_the_token_is_blank {
        use super::*;

        #[test]
        fn it_returns_none() {
            assert_eq!(validation::token(Some("   ".to_owned())), Ok(None));
        }
    }

    mod when_the_token_is_valid {
        use super::*;

        #[test]
        fn it_rejects_a_padded_token() {
            let volume = volume();
            let padded = format!("  {}\n", volume.root_token);

            assert!(matches!(
                validation::token(Some(padded)),
                Err(ApiError::Unauthorized(_))
            ));
        }
    }

    mod when_the_token_is_malformed {
        use super::*;

        #[test]
        fn it_rejects_as_unauthorized() {
            assert_eq!(
                validation::token(Some("not-a-token".to_owned())),
                Err(ApiError::Unauthorized(
                    "Invalid Vaultemort token.".to_owned()
                ))
            );
        }
    }
}

mod required_token {
    use super::*;

    mod when_the_token_is_missing {
        use super::*;

        #[test]
        fn it_rejects_as_unauthorized() {
            assert_eq!(
                validation::required_token(None),
                Err(ApiError::Unauthorized(
                    "Missing Vaultemort token.".to_owned()
                ))
            );
        }
    }

    mod when_the_token_is_blank {
        use super::*;

        #[test]
        fn it_rejects_as_unauthorized() {
            assert_eq!(
                validation::required_token(Some(" ".to_owned())),
                Err(ApiError::Unauthorized(
                    "Missing Vaultemort token.".to_owned()
                ))
            );
        }
    }

    mod when_the_token_is_malformed {
        use super::*;

        #[test]
        fn it_rejects_as_unauthorized() {
            assert_eq!(
                validation::required_token(Some("not-a-token".to_owned())),
                Err(ApiError::Unauthorized(
                    "Invalid Vaultemort token.".to_owned()
                ))
            );
        }
    }

    mod when_the_token_is_valid {
        use super::*;

        #[test]
        fn it_returns_the_token() {
            let volume = volume();

            assert_eq!(
                validation::required_token(Some(volume.root_token.clone())),
                Ok(volume.root_token)
            );
        }
    }
}

mod token_topic {
    use super::*;

    #[test]
    fn it_returns_the_field_before_the_key() {
        assert_eq!(validation::token_topic("root.peer.topic.key"), "topic");
    }
}

mod token_peer_ids {
    use super::*;

    mod when_the_token_lists_peers {
        use super::*;

        #[test]
        fn it_returns_the_fields_between_root_and_topic() {
            assert_eq!(
                validation::token_peer_ids("root.first.second.topic.key"),
                vec!["first".to_owned(), "second".to_owned()]
            );
        }
    }

    mod when_the_token_lists_no_peers {
        use super::*;

        #[test]
        fn it_returns_none() {
            assert!(validation::token_peer_ids("root.topic.key").is_empty());
        }
    }

    mod when_the_token_has_fewer_than_three_fields {
        use super::*;

        #[test]
        fn it_returns_none() {
            assert!(validation::token_peer_ids("short").is_empty());
        }
    }
}

mod member_id {
    use super::*;

    const NODE_ID: &str = "0d82161c9f4fd7010abc5e53b882920145aba97c4e8ee1c8eebd3819a037f62c";

    mod when_the_id_is_64_lowercase_hex_characters {
        use super::*;

        #[test]
        fn it_accepts_only_the_unpadded_id() {
            assert_eq!(validation::member_id(NODE_ID), Ok(()));
            assert!(validation::member_id(&format!(" {NODE_ID} ")).is_err());
        }
    }

    mod when_the_id_has_the_wrong_length {
        use super::*;

        #[test]
        fn it_rejects_as_bad_request() {
            assert_eq!(
                validation::member_id(&NODE_ID[..63]),
                Err(ApiError::BadRequest("Invalid member node ID.".to_owned()))
            );
        }
    }

    mod when_the_id_has_uppercase_characters {
        use super::*;

        #[test]
        fn it_rejects_as_bad_request() {
            assert_eq!(
                validation::member_id(&NODE_ID.to_uppercase()),
                Err(ApiError::BadRequest("Invalid member node ID.".to_owned()))
            );
        }
    }

    mod when_the_id_has_non_hex_characters {
        use super::*;

        #[test]
        fn it_rejects_as_bad_request() {
            let id = format!("{}z", &NODE_ID[..63]);

            assert_eq!(
                validation::member_id(&id),
                Err(ApiError::BadRequest("Invalid member node ID.".to_owned()))
            );
        }
    }
}
