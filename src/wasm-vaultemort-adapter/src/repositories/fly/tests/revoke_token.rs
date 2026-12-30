use super::*;

fn params(credential: &str, external_id: &str) -> RevokeTokenParams {
    RevokeTokenParams {
        credential: credential.to_owned(),
        external_id: external_id.to_owned(),
    }
}

mod when_fly_revokes_the_token {
    use super::*;

    #[tokio::test]
    async fn it_sends_delete_mutation_with_token_id() {
        let (sender, captured) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 200,
            body: r#"{"data":{"deleteLimitedAccessToken":{"token":"tok-old-1"}}}"#.to_owned(),
        })]);

        revoke_token(&sender, &params("FlyV1 fm2_pat", "tok-old-1"))
            .await
            .unwrap();

        let requests = captured.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].url, "https://api.fly.io/graphql");
        assert_eq!(
            requests[0].headers.get("Authorization").map(String::as_str),
            Some("FlyV1 fm2_pat")
        );
        let body: Value = serde_json::from_str(&requests[0].body).unwrap();
        assert_eq!(body["variables"]["input"]["id"], "tok-old-1");
    }
}

mod when_token_is_already_deleted {
    use super::*;

    #[tokio::test]
    async fn it_treats_graphql_token_not_found_as_success() {
        let (sender, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 200,
            body: r#"{"errors":[{"message":"Token not found"}]}"#.to_owned(),
        })]);

        let result = revoke_token(&sender, &params("fo1_pat", "tok-gone")).await;

        assert_eq!(result, Ok(()));
    }

    #[tokio::test]
    async fn it_treats_graphql_token_already_deleted_as_success() {
        let (sender, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 200,
            body: r#"{"errors":[{"message":"Token was already deleted"}]}"#.to_owned(),
        })]);

        let result = revoke_token(&sender, &params("fo1_pat", "tok-gone")).await;

        assert_eq!(result, Ok(()));
    }

    #[tokio::test]
    async fn it_treats_graphql_token_does_not_exist_as_success() {
        let (sender, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 200,
            body: r#"{"errors":[{"message":"Token does not exist"}]}"#.to_owned(),
        })]);

        let result = revoke_token(&sender, &params("fo1_pat", "tok-gone")).await;

        assert_eq!(result, Ok(()));
    }
}

mod when_fly_rejects_the_revoke {
    use super::*;

    #[tokio::test]
    async fn it_does_not_treat_http_404_as_success() {
        let (sender, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 404,
            body: "not found".to_owned(),
        })]);

        let error = revoke_token(&sender, &params("fo1_pat", "tok-1"))
            .await
            .unwrap_err();

        assert_eq!(
            error,
            WasmError::Provider("Fly.io API returned HTTP 404: not found".to_owned())
        );
    }

    #[tokio::test]
    async fn it_fails_on_unrelated_graphql_not_found_errors() {
        let (sender, _) = mock_http_sender(vec![Ok(ExternalHttpResponse {
            status: 200,
            body: r#"{"errors":[{"message":"Organization not found"}]}"#.to_owned(),
        })]);

        let error = revoke_token(&sender, &params("fo1_pat", "tok-1"))
            .await
            .unwrap_err();

        assert_eq!(
            error,
            WasmError::Provider("Fly.io API error: Organization not found".to_owned())
        );
    }
}
