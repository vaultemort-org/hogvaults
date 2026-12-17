use crate::utils::token;

mod root {
    use super::*;

    mod when_token_has_no_peers {
        use super::*;

        #[test]
        fn it_extracts_the_first_segment() {
            assert_eq!(token::root("root123.topic456.secret789"), "root123");
        }
    }

    mod when_token_has_peers {
        use super::*;

        #[test]
        fn it_extracts_the_first_segment() {
            assert_eq!(
                token::root("root123.peerA.peerB.topic456.secret789"),
                "root123"
            );
        }
    }
}

mod topic {
    use super::*;

    mod when_token_has_no_peers {
        use super::*;

        #[test]
        fn it_extracts_the_second_to_last_segment() {
            assert_eq!(token::topic("root123.topic456.secret789"), "topic456");
        }
    }

    mod when_token_has_peers {
        use super::*;

        #[test]
        fn it_extracts_the_second_to_last_segment() {
            assert_eq!(
                token::topic("root123.peerA.peerB.topic456.secret789"),
                "topic456"
            );
        }
    }
}

mod peer_ids {
    use super::*;

    mod when_token_has_no_peers {
        use super::*;

        #[test]
        fn it_returns_empty_list() {
            assert!(token::peer_ids("root123.topic456.secret789").is_empty());
        }
    }

    mod when_token_has_peers {
        use super::*;

        #[test]
        fn it_extracts_all_middle_peer_segments() {
            assert_eq!(
                token::peer_ids("root123.peerA.peerB.topic456.secret789"),
                vec!["peerA".to_owned(), "peerB".to_owned()]
            );
        }
    }

    mod when_token_has_fewer_than_three_segments {
        use super::*;

        #[test]
        fn it_returns_empty_list() {
            assert!(token::peer_ids("only.two").is_empty());
            assert!(token::peer_ids("single").is_empty());
        }
    }
}
