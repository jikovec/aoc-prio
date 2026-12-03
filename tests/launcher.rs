#![forbid(unsafe_code)]

use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::TempDir;

const FRAMEWORK: &str = env!("CARGO_MANIFEST_DIR");
const HEADER: &str = "day\tpart\tstate\tstar\treference\toptimized\ttest\treference_ns\toptimized_ns\tprofile\tvisual\tcomplexity\n";

struct AnnualFixture {
    directory: TempDir,
    git_dir: PathBuf,
}

impl AnnualFixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let git_dir = Command::new("git")
            .current_dir(FRAMEWORK)
            .args(["rev-parse", "--absolute-git-dir"])
            .output()
            .unwrap();
        assert!(git_dir.status.success());
        let git_dir = String::from_utf8(git_dir.stdout).unwrap().trim_end().into();
        let fixture = Self { directory, git_dir };
        fs::create_dir(fixture.root().join("test-objects")).unwrap();
        fixture.write(
            "event.tsv",
            "year\t2099\nday\tdate\tparts\n1\t2099-12-01\t2\n",
        );
        let mut progress = format!("release\t0.1.0\nframework\ttest\n{HEADER}");
        for part in 1..=2 {
            progress.push_str(&format!(
                "1\t{part}\tnot-started\tno\tno\tno\t-\t-\t-\tno\tno\t-\n"
            ));
        }
        fixture.write("progress.tsv", progress);
        fixture.write(
            "README.md",
            "<!-- aoc-prio:progress:start -->\n\n<!-- aoc-prio:progress:end -->\n",
        );
        fixture.write(
            "framework/prio.package.prio",
            include_bytes!("../prio.package.prio"),
        );
        fixture.write(
            "framework/lib/utilities.prio",
            include_bytes!("../lib/utilities.prio"),
        );
        fixture.write("prio.package.prio", "# Test package\nprio: 0.0.3\nnamespace: aoc.fixture\n\n## record package\nformat: 1\nid: aoc.fixture\nversion: \"0.1.0\"\n\n## record dependency.framework\nid: aoc.framework\nversion: \"0.1.0\"\npath: framework\n");
        fixture.lock();
        fixture
    }

    fn lock(&self) {
        let prio = std::env::var_os("PRIO").unwrap_or_else(|| "prio".into());
        let output = Command::new(prio)
            .current_dir(self.root())
            .args(["lock", "--package", "."])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn root(&self) -> &Path {
        self.directory.path()
    }

    fn write(&self, path: &str, data: impl AsRef<[u8]>) {
        let path = self.root().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }

    // Use an isolated work tree and index with the framework's existing Git
    // metadata. The test only stages synthetic files in that isolated index.
    fn apply_git_fixture(&self, command: &mut Command) {
        command
            .env("GIT_DIR", &self.git_dir)
            .env("GIT_WORK_TREE", self.root())
            .env("GIT_INDEX_FILE", self.root().join("test-index"))
            .env("GIT_OBJECT_DIRECTORY", self.root().join("test-objects"))
            .current_dir(self.root());
    }

    fn invoke(&self, args: &[&str], success: bool) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_aoc"));
        self.apply_git_fixture(&mut command);
        let output = command
            .arg("--root")
            .arg(self.root())
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            output.status.success(),
            success,
            "{args:?}\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
        output
    }
}

#[test]
fn launcher_workflow_uses_real_prio_and_preserves_input() {
    let fixture = AnnualFixture::new();
    let init = ["init", "--day", "1"];
    fixture.invoke(&init, true);
    let source = fixture.root().join("days/day01.prio");
    let original = fs::read_to_string(&source).unwrap();
    fixture.invoke(&init, false);
    assert_eq!(fs::read_to_string(&source).unwrap(), original);

    let input = "synthetic α\r\n";
    fixture.write("inputs/day01.txt", input);
    let run = ["run", "--day", "1", "--part", "1"];
    fixture.invoke(&run, false);
    let stub = "error(\"part 1 not implemented\")";
    fs::write(
        &source,
        original
            .replace(stub, "return text")
            .replace("error(\"part 2 not implemented\")", "return #text"),
    )
    .unwrap();
    std::thread::scope(|scope| {
        let first = scope.spawn(|| fixture.invoke(&run, true));
        let second = fixture.invoke(&run, true);
        for output in [first.join().unwrap(), second] {
            let actual: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(actual, input);
        }
    });

    let cache = fixture.root().join(".aoc/build/day01");
    let executable = cache.join("day01");
    assert!(!cache.join("program.prio").exists());
    let manifest = cache.join("manifest.json");
    let manifest_before: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    let executable_modified = fs::metadata(&executable).unwrap().modified().unwrap();
    let manifest_modified = fs::metadata(&manifest).unwrap().modified().unwrap();
    fixture.write("inputs/day01.txt", "a\nb\n");
    let part2 = fixture.invoke(&["run", "--day", "1", "--part", "2"], true);
    assert_eq!(serde_json::from_slice::<Value>(&part2.stdout).unwrap(), 4);
    assert_eq!(
        fs::metadata(&executable).unwrap().modified().unwrap(),
        executable_modified
    );
    assert_eq!(
        fs::metadata(&manifest).unwrap().modified().unwrap(),
        manifest_modified
    );
    assert!(!cache.join("input.json").exists());
    assert!(!cache.join("report.json").exists());

    fs::write(
        &source,
        original.replace(stub, "return #util.aoc_lines(text)"),
    )
    .unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&fixture.invoke(&run, true).stdout).unwrap(),
        2
    );
    let manifest_after: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    assert_ne!(manifest_before["build_key"], manifest_after["build_key"]);
    assert_eq!(
        manifest_after["source"]["name"],
        "aoc.fixture/days/day01.prio"
    );
    assert_eq!(
        manifest_after["source"]["modules"][0]["package"],
        "aoc.framework"
    );
    let helper = include_str!("../lib/utilities.prio");
    fixture.write(
        "framework/lib/utilities.prio",
        format!("{helper}\n> Synthetic source change\n"),
    );
    let stale = fixture.invoke(&run, false);
    assert!(String::from_utf8_lossy(&stale.stderr).contains("stale package lock"));
    fixture.lock();
    assert_eq!(
        serde_json::from_slice::<Value>(&fixture.invoke(&run, true).stdout).unwrap(),
        2
    );
    let relocked: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    assert_ne!(manifest_after["build_key"], relocked["build_key"]);
    fs::write(&executable, "invalid cached executable").unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&fixture.invoke(&run, true).stdout).unwrap(),
        2
    );

    let examples = "tests/day01.json";
    fixture.write(
        examples,
        json!([{ "text": "a\nb\n", "part": 1, "expected": 2 }]).to_string(),
    );
    fixture.invoke(&["test", "--day", "1"], true);
    fixture.invoke(&["verify"], true);

    fixture.write(
        examples,
        json!([{ "text": "a\n", "part": 1, "expected": true }]).to_string(),
    );
    let failure = fixture.invoke(&["test", "--day", "1"], false);
    assert!(String::from_utf8_lossy(&failure.stderr).contains("synthetic fixture 1 failed"));
    fixture.invoke(&["complete", "--day", "1", "--part", "1"], false);
    fixture.invoke(
        &["complete", "--day", "1", "--part", "1", "--confirm-star"],
        true,
    );
    let output = fixture.invoke(&["progress"], true);
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("1/2 confirmed stars; 0/2 verified parts")
    );
    fixture.invoke(&["readme", "--check"], true);

    let mut git = Command::new("git");
    fixture.apply_git_fixture(&mut git);
    assert!(
        git.args(["add", "--", "inputs/day01.txt"])
            .status()
            .unwrap()
            .success()
    );
    let failure = fixture.invoke(&["verify"], false);
    assert!(
        String::from_utf8_lossy(&failure.stderr)
            .contains("restricted tracked path: inputs/day01.txt")
    );
}
