use std::{fs, os::unix::fs::PermissionsExt};

use tempfile::tempdir;

use crate::utils::{api_error::ApiError, storage};

mod write_atomic {
    use super::*;

    mod when_the_temporary_filename_is_too_long {
        use super::*;

        #[test]
        fn it_reports_the_open_failure_without_creating_the_target() {
            let directory = tempdir().unwrap();
            let path = directory.path().join("a".repeat(255));

            let result = storage::write_atomic(&path, b"data", 0o600);

            assert!(
                matches!(result, Err(ApiError::Internal(error)) if error.detail.starts_with("failed to open temp file:"))
            );
            assert!(!path.exists());
        }
    }

    mod when_the_parent_directory_is_missing {
        use super::*;

        #[test]
        fn it_creates_it_and_writes_the_file() {
            let directory = tempdir().unwrap();
            let path = directory.path().join("nested/volume/file.txt");

            storage::write_atomic(&path, b"hello", 0o644).unwrap();

            assert_eq!(fs::read(&path).unwrap(), b"hello");
        }
    }

    mod when_the_file_already_exists {
        use super::*;

        #[test]
        fn it_replaces_the_content() {
            let directory = tempdir().unwrap();
            let path = directory.path().join("file.txt");
            fs::write(&path, b"old content that is longer").unwrap();

            storage::write_atomic(&path, b"new", 0o644).unwrap();

            assert_eq!(fs::read(&path).unwrap(), b"new");
        }
    }

    mod when_a_reader_has_the_old_file_open {
        use super::*;

        #[test]
        fn it_replaces_the_file_without_changing_the_open_copy() {
            let directory = tempdir().unwrap();
            let path = directory.path().join("secret");
            fs::write(&path, b"old").unwrap();
            let reader = fs::File::open(&path).unwrap();

            storage::write_atomic(&path, b"new", 0o600).unwrap();

            assert_eq!(std::io::read_to_string(reader).unwrap(), "old");
            assert_eq!(fs::read(path).unwrap(), b"new");
        }
    }

    mod when_the_new_content_is_empty {
        use super::*;

        #[test]
        fn it_replaces_the_previous_content_with_an_empty_file() {
            let directory = tempdir().unwrap();
            let path = directory.path().join("secret");
            fs::write(&path, b"previous value").unwrap();

            storage::write_atomic(&path, b"", 0o600).unwrap();

            assert!(fs::read(path).unwrap().is_empty());
        }
    }

    mod when_a_mode_is_given {
        use super::*;

        #[test]
        fn it_applies_it_to_the_file() {
            let directory = tempdir().unwrap();
            let path = directory.path().join("secret");

            storage::write_atomic(&path, b"token", 0o600).unwrap();

            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    mod after_writing {
        use super::*;

        #[test]
        fn it_leaves_no_temporary_files_behind() {
            let directory = tempdir().unwrap();

            storage::write_atomic(&directory.path().join("file.txt"), b"data", 0o644).unwrap();

            let names: Vec<_> = fs::read_dir(directory.path())
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect();
            assert_eq!(names, vec!["file.txt"]);
        }
    }

    mod when_the_target_is_an_existing_directory {
        use super::*;

        #[test]
        fn it_returns_an_internal_error_and_keeps_the_directory() {
            let directory = tempdir().unwrap();
            let target = directory.path().join("taken");
            fs::create_dir(&target).unwrap();
            fs::write(target.join("inside"), b"keep me").unwrap();

            let result = storage::write_atomic(&target, b"data", 0o644);

            assert!(matches!(result, Err(ApiError::Internal(_))));
            assert_eq!(fs::read(target.join("inside")).unwrap(), b"keep me");
        }
    }

    mod when_the_parent_path_is_a_file {
        use super::*;

        #[test]
        fn it_returns_an_internal_error() {
            let directory = tempdir().unwrap();
            let blocker = directory.path().join("blocker");
            fs::write(&blocker, b"a file, not a directory").unwrap();

            let result = storage::write_atomic(&blocker.join("file.txt"), b"data", 0o644);

            assert!(matches!(result, Err(ApiError::Internal(_))));
        }
    }
}
