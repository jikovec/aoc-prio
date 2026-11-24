use aoc_rust::project::{self, NewYear};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "aoc-project-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn config() -> NewYear {
    NewYear {
        year: 2028,
        first_date: "2028-02-28".to_owned(),
        days: 3,
        parts: 2,
        final_parts: 1,
        framework_revision: "a".repeat(40),
    }
}

#[test]
fn calendar_handles_leap_day_and_per_day_part_counts() {
    let temp = Temp::new();
    let root = temp.0.join("annual");
    project::new_year(&root, &config()).unwrap();
    assert!(
        fs::read_to_string(root.join("event.tsv"))
            .unwrap()
            .contains("day\tdate\tparts\n1\t2028-02-28\t2\n2\t2028-02-29\t2\n3\t2028-03-01\t1\n")
    );
    let progress = fs::read_to_string(root.join("progress.tsv")).unwrap();
    assert!(progress.lines().skip(3).all(|row| row.ends_with("\t-")));
    assert!(project::days(&root).unwrap().is_empty());
    assert!(project::status(&root).unwrap().contains("0/5 stars"));
    project::readme(&root, true).unwrap();

    project::init_day(&root, 3).unwrap();
    assert_eq!(project::days(&root).unwrap(), [3]);
    assert!(root.join("src/bin/day03/part1.rs").is_file());
    assert!(!root.join("src/bin/day03/part2.rs").exists());
    assert!(project::complete(&root, 3, 2).is_err());
}

#[test]
fn scaffolding_preserves_existing_work_and_invalid_destinations() {
    let temp = Temp::new();
    let root = temp.0.join("annual");
    project::new_year(&root, &config()).unwrap();
    fs::write(root.join("docs/days/day01.md"), "Owner edits").unwrap();
    assert!(project::init_day(&root, 1).is_err());
    assert_eq!(
        fs::read_to_string(root.join("docs/days/day01.md")).unwrap(),
        "Owner edits"
    );
    assert!(!root.join("src/bin/day01").exists());
    assert!(project::new_year(&root, &config()).is_err());
    assert!(project::init_day(&root, 99).is_err());
    assert!(project::days(&root).unwrap().is_empty());
}

#[test]
fn manual_stars_are_independent_and_readme_check_detects_staleness() {
    let temp = Temp::new();
    let root = temp.0.join("annual");
    project::new_year(&root, &config()).unwrap();
    assert!(project::complete(&root, 1, 1).is_err());
    project::init_day(&root, 1).unwrap();
    project::complete(&root, 1, 1).unwrap();
    project::complete(&root, 1, 1).unwrap();
    assert!(project::status(&root).unwrap().contains("1/5 stars"));
    assert!(
        project::status(&root)
            .unwrap()
            .contains("0/5 locally implemented parts")
    );
    assert!(project::readme(&root, true).is_err());
    project::readme(&root, false).unwrap();
    let file = root.join("README.md");
    let original = fs::read(&file).unwrap();
    project::readme(&root, false).unwrap();
    assert_eq!(fs::read(&file).unwrap(), original);
    project::readme(&root, true).unwrap();
}

#[test]
fn rejects_duplicate_rows_and_inconsistent_variant_flags() {
    let temp = Temp::new();
    let root = temp.0.join("annual");
    project::new_year(&root, &config()).unwrap();

    let path = root.join("progress.tsv");
    let original = fs::read_to_string(&path).unwrap();
    let first_row = original.lines().nth(3).unwrap();
    fs::write(&path, format!("{original}{first_row}\n")).unwrap();
    assert!(project::validate(&root).is_err());

    fs::write(
        &path,
        original.replacen("not-started\tno\tno\tno", "verified\tno\tno\tyes", 1),
    )
    .unwrap();
    assert!(project::validate(&root).is_err());
}

#[test]
fn configure_release_rejects_invalid_versions_and_updates_readme_on_request() {
    let temp = Temp::new();
    let root = temp.0.join("annual");
    project::new_year(&root, &config()).unwrap();
    assert!(project::configure_release(&root, "0.02.0").is_err());
    assert_eq!(project::release(&root).unwrap(), "0.1.0");
    project::configure_release(&root, "0.2.0").unwrap();
    assert_eq!(project::release(&root).unwrap(), "0.2.0");
    assert!(project::readme(&root, true).is_err());
    project::readme(&root, false).unwrap();
    assert!(
        fs::read_to_string(root.join("README.md"))
            .unwrap()
            .contains("`v0.2.0`")
    );
}

#[test]
fn malformed_or_noncanonical_day_bin_is_detected() {
    let temp = Temp::new();
    let root = temp.0.join("annual");
    project::new_year(&root, &config()).unwrap();
    fs::write(root.join("src/bin/day01.rs"), "fn main() {}").unwrap();
    assert!(project::days(&root).is_err());
}
