use super::*;

mod when_generating_a_member_with_admin_and_persistent_node_peers {
    use super::*;

    #[tokio::test]
    async fn it_embeds_requested_peers_in_generated_token() {
        let vault = test_vault();
        seed(
            &vault,
            vec![vaultemort::usecases::publish_vault::Operation::Set(
                "/app/KEY".to_owned(),
                "val".to_owned(),
            )],
        )
        .await;
        let admin = delegated_admin(&vault).await;
        let node = member(&vault).await;
        let persistent_node_ids_json = serde_json::to_string(&vec![node.id.clone()]).unwrap();

        let generated = generate_member_usecase(RawParams {
            token: admin.token,
            peer_with_admin: true,
            peer_with_persistent_nodes: true,
            persistent_node_ids_json,
        })
        .await
        .unwrap();

        let parsed = validation::parse_token(&generated.token).unwrap();
        let peers = validation::token_peer_ids(&generated.token);
        assert_eq!(vaultemort_adapter::member_id(&parsed), generated.id);
        assert!(peers.contains(&admin.id));
        assert!(peers.contains(&node.id));
    }
}
