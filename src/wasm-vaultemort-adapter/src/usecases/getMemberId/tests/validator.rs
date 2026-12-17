use super::*;

mod when_token_is_invalid {
    use super::*;

    #[test]
    fn it_rejects_with_unauthorized() {
        let error = rejection(parse_params(RawParams {
            token: "invalid".to_owned(),
        }));

        assert_eq!(
            error,
            WasmError::Unauthorized("Invalid Vaultemort token.".to_owned())
        );
    }
}

mod when_token_is_valid {
    use super::*;

    #[test]
    fn it_accepts_params() {
        let vault = test_vault();

        let result = parse_params(RawParams {
            token: vault.root_token,
        });

        assert!(result.is_ok());
    }
}
