use super::*;

mod when_the_file_is_new {
    use super::*;

    #[test]
    fn it_creates_a_private_export() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("vault.json");

        write(&path, b"vault").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"vault");
        let permissions = fs::metadata(&path).unwrap().permissions();
        assert_eq!(permissions.mode() & 0o777, 0o600);
    }
}

mod when_replacing_a_backup {
    use super::*;

    #[test]
    fn it_replaces_the_file_without_modifying_the_original() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("vault.json");
        fs::write(&path, b"previous backup").unwrap();
        let mut original = fs::File::open(&path).unwrap();

        write(&path, b"new backup").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"new backup");
        let mut content = Vec::new();
        original.read_to_end(&mut content).unwrap();
        assert_eq!(content, b"previous backup");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }
}

mod when_the_destination_is_a_directory {
    use super::*;

    #[test]
    fn it_leaves_the_directory_intact_and_removes_the_temporary_file() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("backups");
        fs::create_dir(&path).unwrap();
        let backup = path.join("vault.json");
        fs::write(&backup, b"previous backup").unwrap();

        let result = write(&path, b"new backup");

        assert!(result.is_err());
        assert_eq!(fs::read(&backup).unwrap(), b"previous backup");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }
}

mod when_the_path_has_no_parent {
    use super::*;

    #[test]
    fn it_rejects_the_path() {
        let result = write(Path::new("/"), b"vault");

        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidInput);
    }
}
