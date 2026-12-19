use super::*;

fn contents(bytes: &[u8]) -> FolderContents {
    let mut contents = FolderContents::default();
    contents.add("a.xml".into(), Some(bytes));
    contents
}

#[test]
fn test_imp022_a_file_s_contents_tell_whether_it_changed() {
    assert_eq!(contents(b"one"), contents(b"one"));
    assert_ne!(contents(b"one"), contents(b"two"));
    let mut unopened = FolderContents::default();
    unopened.add("a.xml".into(), None);
    assert_ne!(contents(b"one"), unopened);
}

#[test]
fn test_imp022_a_folder_chosen_again_has_no_preview() {
    let folder = MigrationFolder::default();
    assert_eq!(folder.to_migrate(), None);
    let (a, b) = (PathBuf::from("a"), PathBuf::from("b"));
    folder.choose(a.clone());
    folder.previewed(&a, contents(b"one"));
    assert_eq!(
        folder.to_migrate(),
        Some((a.clone(), Some(contents(b"one"))))
    );
    folder.choose(b.clone());
    // The preview of the folder left arrives late.
    folder.previewed(&a, contents(b"one"));
    assert_eq!(folder.to_migrate(), Some((b, None)));
}
