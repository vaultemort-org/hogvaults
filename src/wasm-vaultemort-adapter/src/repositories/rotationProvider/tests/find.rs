use super::*;

mod when_provider_is_registered {
    use super::*;

    #[test]
    fn it_returns_fly_and_planetscale_providers() {
        let fly = find("fly").unwrap();
        let planetscale = find("planetscale").unwrap();

        assert_eq!(fly.id, "fly");
        assert_eq!(planetscale.id, "planetscale");
    }
}

mod when_provider_is_unknown {
    use super::*;

    #[test]
    fn it_returns_bad_request() {
        let error = find("unknown").err().unwrap();

        assert_eq!(
            error,
            WasmError::BadRequest("Unsupported rotation provider.".to_owned())
        );
    }
}
