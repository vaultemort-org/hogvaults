use super::*;

mod when_token_is_valid {
    use super::*;

    #[test]
    fn it_returns_the_member_id() {
        let vault = test_vault();

        let id = get_member_id_usecase(RawParams {
            token: vault.root_token,
        })
        .unwrap();

        assert_eq!(id, vault.root_id);
    }
}
