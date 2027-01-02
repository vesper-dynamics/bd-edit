use bd_edit::{files::FileBase, find, git, project::Catalog, syntax};
use std::fs;
#[test]
fn exact_file_saves_preserve_line_endings_and_refuse_external_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let f = tmp.path().join("sample.rs");
    fs::write(&f, b"hello\r\nworld\r\n").unwrap();
    let base = FileBase::open(&f, false).unwrap();
    assert_eq!(base.text(), "hello\nworld\n");
    let saved = base.save("hello\nthere\n").unwrap();
    assert_eq!(fs::read(&f).unwrap(), b"hello\r\nthere\r\n");
    assert_eq!(saved.text(), "hello\nthere\n");
    fs::write(&f, b"outside edit\r\n").unwrap();
    assert!(saved.save("lost").is_err());
    assert_eq!(fs::read(&f).unwrap(), b"outside edit\r\n");
}
#[test]
fn new_file_and_links_do_not_clobber() {
    let tmp = tempfile::tempdir().unwrap();
    let f = tmp.path().join("new.txt");
    let base = FileBase::open(&f, true).unwrap();
    assert!(!f.exists());
    fs::write(&f, "keep").unwrap();
    assert!(base.save("bad").is_err());
    let f2 = tmp.path().join("next.txt");
    let saved = FileBase::open(&f2, true).unwrap().save("next").unwrap();
    assert_eq!(fs::read_to_string(&f2).unwrap(), "next");
    let alias = tmp.path().join("link.txt");
    fs::hard_link(&f2, &alias).unwrap();
    assert!(saved.save("bad").is_err());
    let symlink = tmp.path().join("sym.txt");
    std::os::unix::fs::symlink(&f2, &symlink).unwrap();
    assert!(FileBase::open(&symlink, false).is_err());
    assert_eq!(fs::read_to_string(&alias).unwrap(), "next");
}
#[test]
fn project_tree_search_and_unicode_find() {
    let tmp = tempfile::tempdir().unwrap();
    fs::create_dir(tmp.path().join("src")).unwrap();
    fs::write(
        tmp.path().join("src/main.rs"),
        "fn main() { // fixture\n    let hello = \"😀\";\n}\n",
    )
    .unwrap();
    fs::write(tmp.path().join(".secret"), "fixture").unwrap();
    let catalog = Catalog::scan(tmp.path()).unwrap();
    assert_eq!(catalog.entries.len(), 2);
    let hits = catalog.search("fixture").unwrap().0;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].line, 1);
    assert_eq!(catalog.quick("main.rs").unwrap().len(), 1);
    let session =
        bd_editor::document::session::Session::try_new("😀 fixture\nfixture", 100).unwrap();
    let snap = session.committed();
    assert_eq!(find::next(&snap, "fixture", 0, false).unwrap(), Some(5..12));
    assert_eq!(
        find::next(&snap, "fixture", snap.bytes(), true).unwrap(),
        Some(13..20)
    );
    assert_eq!(syntax::source("let a = 42; // done").len(), 3);
}
#[test]
fn git_fixture_projects_actual_status_and_line_markers() {
    let tmp = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        let result = std::process::Command::new("git")
            .args(args)
            .current_dir(tmp.path())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    };
    run(&["init", "-b", "main"]);
    fs::write(tmp.path().join("file.txt"), "one\ntwo\n").unwrap();
    run(&["add", "file.txt"]);
    run(&[
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@invalid",
        "commit",
        "-m",
        "fixture",
    ]);
    let path = tmp.path().join("file.txt");
    fs::write(&path, "one\nchanged\nthree\n").unwrap();
    let (label, status) = git::status(tmp.path());
    assert!(label.contains("main"));
    assert!(status.contains_key("file.txt"));
    assert!(!git::markers(tmp.path(), &path).is_empty());
}

#[test]
fn save_copy_recovers_draft_without_touching_original() {
    let tmp = tempfile::tempdir().unwrap();
    let original = tmp.path().join("original.txt");
    fs::write(&original, b"old\r\n").unwrap();
    let base = FileBase::open(&original, false).unwrap();
    fs::write(&original, b"outside\r\n").unwrap();
    assert!(base.save("draft\n").is_err());
    let copy = tmp.path().join("recovery.txt");
    let target = base.copy_target(&copy).unwrap();
    target.save("draft\n").unwrap();
    assert_eq!(fs::read(&original).unwrap(), b"outside\r\n");
    assert_eq!(fs::read(&copy).unwrap(), b"draft\r\n");
    assert!(base.copy_target(&copy).is_err());
}
