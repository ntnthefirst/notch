use super::*;
use crate::platform::scratch;

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_file_carries_a_part_name_until_it_is_kept() {
    let folder = scratch::folder("output-file");
    let part = PartFile::create(&folder, "report", "pdf").unwrap();
    assert_eq!(names(&folder), ["report.pdf.part"]);
    fs::write(part.path(), "done").unwrap();

    let kept = part.keep().unwrap();
    assert_eq!(kept, folder.join("report.pdf"));
    assert_eq!(names(&folder), ["report.pdf"]);
    assert_eq!(fs::read_to_string(kept).unwrap(), "done");
}

#[test]
fn a_file_that_is_not_kept_removes_itself() {
    let folder = scratch::folder("output-dropped");
    fs::write(folder.join("original.png"), "mine").unwrap();
    let part = PartFile::create(&folder, "original", "jpg").unwrap();
    fs::write(part.path(), "half").unwrap();
    drop(part);
    assert_eq!(names(&folder), ["original.png"]);
}

#[test]
fn an_existing_file_is_never_overwritten() {
    let folder = scratch::folder("output-taken");
    fs::write(folder.join("report.pdf"), "old").unwrap();
    fs::write(folder.join("report (2).pdf"), "older").unwrap();

    let part = PartFile::create(&folder, "report", "pdf").unwrap();
    assert_eq!(part.path(), folder.join("report (3).pdf.part"));
    fs::write(part.path(), "new").unwrap();
    assert_eq!(part.keep().unwrap(), folder.join("report (3).pdf"));

    assert_eq!(
        fs::read_to_string(folder.join("report.pdf")).unwrap(),
        "old"
    );
    assert_eq!(
        fs::read_to_string(folder.join("report (2).pdf")).unwrap(),
        "older"
    );
    assert_eq!(
        fs::read_to_string(folder.join("report (3).pdf")).unwrap(),
        "new"
    );
}

#[test]
fn someone_elses_part_file_is_left_alone() {
    let folder = scratch::folder("output-foreign-part");
    fs::write(folder.join("report.pdf.part"), "theirs").unwrap();

    let part = PartFile::create(&folder, "report", "pdf").unwrap();
    assert_eq!(part.path(), folder.join("report (2).pdf.part"));
    drop(part);
    assert_eq!(names(&folder), ["report.pdf.part"]);
    assert_eq!(
        fs::read_to_string(folder.join("report.pdf.part")).unwrap(),
        "theirs"
    );
}

#[test]
fn a_name_that_was_taken_in_the_meantime_is_not_replaced() {
    let folder = scratch::folder("output-race");
    let part = PartFile::create(&folder, "report", "pdf").unwrap();
    fs::write(part.path(), "new").unwrap();
    // Another program saves a file under the same name while we work.
    fs::write(folder.join("report.pdf"), "theirs").unwrap();

    assert_eq!(part.keep().unwrap(), folder.join("report (2).pdf"));
    assert_eq!(
        fs::read_to_string(folder.join("report.pdf")).unwrap(),
        "theirs"
    );
    assert_eq!(names(&folder), ["report (2).pdf", "report.pdf"]);
}

#[test]
fn a_folder_of_results_is_kept_as_a_whole() {
    let folder = scratch::folder("output-folder");
    fs::create_dir(folder.join("scan")).unwrap();
    let mut part = PartFolder::create(&folder, "scan").unwrap();
    for name in ["scan-1.png", "scan-2.png"] {
        fs::write(part.file(name), name).unwrap();
    }
    assert_eq!(names(&folder), ["scan", "scan (2).part"]);

    let kept = part.keep().unwrap();
    assert_eq!(kept, folder.join("scan (2)"));
    assert_eq!(names(&kept), ["scan-1.png", "scan-2.png"]);
    assert_eq!(names(&folder.join("scan")), Vec::<String>::new());
}

#[test]
fn a_folder_that_is_not_kept_removes_only_what_it_made() {
    let folder = scratch::folder("output-folder-dropped");
    let mut part = PartFolder::create(&folder, "scan").unwrap();
    fs::write(part.file("scan-1.png"), "ours").unwrap();
    // A file that was announced but never written is no problem.
    let _never_written = part.file("scan-2.png");
    drop(part);
    assert_eq!(names(&folder), Vec::<String>::new());

    let mut part = PartFolder::create(&folder, "scan").unwrap();
    fs::write(part.file("scan-1.png"), "ours").unwrap();
    // Someone else put a file in our folder. It is not ours to remove.
    fs::write(folder.join("scan.part").join("notes.txt"), "theirs").unwrap();
    drop(part);
    assert_eq!(names(&folder), ["scan.part"]);
    assert_eq!(names(&folder.join("scan.part")), ["notes.txt"]);
}

#[test]
fn a_folder_that_does_not_exist_is_an_error_not_a_new_folder() {
    let folder = scratch::folder("output-missing").join("gone");
    assert!(PartFile::create(&folder, "report", "pdf").is_err());
    assert!(PartFolder::create(&folder, "report").is_err());
    assert!(!folder.exists());
}

#[test]
fn a_file_is_placed_beside_itself_under_its_own_name() {
    let folder = scratch::folder("output-place");
    let file = folder.join("holiday.photo.JPG");
    fs::write(&file, "x").unwrap();
    assert_eq!(
        place(&file),
        Some((folder.clone(), "holiday.photo".to_owned()))
    );

    let sub = folder.join("my.folder");
    fs::create_dir(&sub).unwrap();
    assert_eq!(place(&sub), Some((folder, "my.folder".to_owned())));
    assert_eq!(place(Path::new(r"C:\")), None);
}
