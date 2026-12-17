use vaultemort::identity::{self, SignatureRecord};

use super::*;

mod when_signing_a_request {
    use super::*;

    #[test]
    fn it_produces_a_verifiable_signature_and_deduplicates_peers() {
        let vault = test_vault();
        let peer_a = "peer-a".to_owned();
        let peer_b = "peer-b".to_owned();
        let extra_peers_json = serde_json::to_string(&vec![&peer_a, &peer_b, &peer_a]).unwrap();

        let signed = sign_admin_request_usecase(RawParams {
            token: vault.root_token.clone(),
            action: "create_node".to_owned(),
            payload: "node-123".to_owned(),
            extra_peers_json,
        })
        .unwrap();

        assert_eq!(signed.root, vault.root_id);
        assert_eq!(signed.signer, vault.root_id);
        assert_eq!(signed.action, "create_node");
        assert_eq!(signed.payload, "node-123");
        assert_eq!(signed.peers, vec![peer_a, peer_b]);

        let joined_peers = signed.peers.join(",");
        let message = format!(
            "hogvaults:v1:{}:{}:{}:{}:{}:{}:{}",
            signed.action,
            signed.root,
            joined_peers,
            signed.topic,
            signed.vault_id,
            signed.timestamp,
            signed.payload
        );
        let record = SignatureRecord {
            signer: identity::parse_id(&signed.signer).unwrap(),
            signature: signed.signature,
        };
        assert!(identity::verify_signature(&record, message.as_bytes()).is_ok());
    }
}
