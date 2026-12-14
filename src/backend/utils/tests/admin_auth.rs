use std::time::{SystemTime, UNIX_EPOCH};

use vaultemort::identity;

use crate::utils::{
    admin_auth::{self, SignedAdminRequest},
    api_error::ApiError,
    test_support::*,
    validation,
};

mod verify {
    use super::*;

    #[test]
    fn it_accepts_a_valid_signed_request() {
        let volume = volume();
        let header = sign_admin_auth(&volume.root_token, "list_nodes", "");

        let verified = admin_auth::verify(Some(header), "list_nodes", "").unwrap();

        assert_eq!(verified.root, validation::token_root(&volume.root_token));
        assert_eq!(verified.topic, validation::token_topic(&volume.root_token));
    }

    #[test]
    fn it_rejects_missing_or_malformed_headers() {
        assert!(matches!(
            rejection(admin_auth::verify(None, "list_nodes", "")),
            ApiError::Unauthorized(_)
        ));
        assert!(matches!(
            rejection(admin_auth::verify(Some("  ".to_owned()), "list_nodes", "")),
            ApiError::Unauthorized(_)
        ));
        assert!(matches!(
            rejection(admin_auth::verify(
                Some("not-json".to_owned()),
                "list_nodes",
                ""
            )),
            ApiError::Unauthorized(_)
        ));
    }

    #[test]
    fn it_rejects_mismatched_action_payload_and_expired_timestamps() {
        let volume = volume();
        let header = sign_admin_auth(&volume.root_token, "list_nodes", "");

        assert!(matches!(
            rejection(admin_auth::verify(Some(header.clone()), "delete_node", "")),
            ApiError::Unauthorized(_)
        ));
        assert!(matches!(
            rejection(admin_auth::verify(Some(header), "list_nodes", "extra")),
            ApiError::Unauthorized(_)
        ));

        let member = identity::parse_token(Some(&volume.root_token)).unwrap();
        let root = validation::token_root(&volume.root_token).to_owned();
        let peers: Vec<String> = Vec::new();
        let topic = validation::token_topic(&volume.root_token).to_owned();
        let vault_id = identity::vault_id(&member);
        let expired = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            .saturating_sub(120);
        let message = admin_auth::signing_message(
            "list_nodes",
            &root,
            &peers,
            &topic,
            &vault_id,
            expired,
            "",
        );
        let record = identity::sign_for_member(&member, message.as_bytes());
        let expired_header = serde_json::to_string(&SignedAdminRequest {
            root,
            peers,
            topic,
            vault_id,
            action: "list_nodes".to_owned(),
            payload: String::new(),
            timestamp: expired,
            signer: record.signer.to_string(),
            signature: record.signature,
        })
        .unwrap();

        assert!(matches!(
            rejection(admin_auth::verify(Some(expired_header), "list_nodes", "")),
            ApiError::Unauthorized(_)
        ));
    }
}
