use super::{Result, cargo, project};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const FRAMEWORK: &str = "https://github.com/jikovec/aoc-rust";
const LOCK_SOURCE: &str = "git+https://github.com/jikovec/aoc-rust?rev=";

pub(super) fn revision(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn version(value: &str) -> bool {
    let components: Vec<_> = value.split('.').collect();
    components.len() == 3
        && components.iter().all(|part| {
            !part.is_empty()
                && part.bytes().all(|byte| byte.is_ascii_digit())
                && (part.len() == 1 || !part.starts_with('0'))
        })
}

fn quoted<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.trim()
        .strip_prefix(key)?
        .trim_start()
        .strip_prefix('=')?
        .trim_start()
        .strip_prefix('"')?
        .strip_suffix('"')
}

fn field<'a>(section: &'a str, key: &str) -> Result<&'a str> {
    let mut entries = section.lines().filter_map(|line| quoted(line, key));
    match (entries.next(), entries.next()) {
        (Some(value), None) => Ok(value),
        _ => Err(format!("expected one quoted {key} field").into()),
    }
}

fn package_section(manifest: &str) -> Result<&str> {
    let start = manifest
        .lines()
        .position(|line| line.trim() == "[package]")
        .ok_or("Cargo.toml needs a [package] section")?;
    let content = manifest.split_inclusive('\n').skip(start + 1);
    let offset = manifest
        .split_inclusive('\n')
        .take(start + 1)
        .map(str::len)
        .sum::<usize>();
    let size = content
        .take_while(|line| !line.trim_start().starts_with('['))
        .map(str::len)
        .sum::<usize>();
    Ok(&manifest[offset..offset + size])
}

fn output(command: &mut Command) -> Result<String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let result = command
        .output()
        .map_err(|error| format!("could not start {program}: {error}"))?;
    if !result.status.success() {
        return Err(format!(
            "{program} exited with {}: {}",
            result.status,
            String::from_utf8_lossy(&result.stderr).trim()
        )
        .into());
    }
    Ok(String::from_utf8(result.stdout)?)
}

fn git(root: &Path, args: &[&str]) -> Result<String> {
    output(Command::new("git").current_dir(root).args(args))
}

fn permitted_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    if matches!(lower.as_str(), "inputs/.gitignore" | "benchmarks/readme.md") {
        return lower == path || path == "benchmarks/README.md";
    }
    let components: Vec<_> = lower.split('/').collect();
    let filename = components.last().copied().unwrap_or_default();
    let reserved = components.iter().any(|component| {
        matches!(
            *component,
            "inputs"
                | "profiles"
                | "visualizations"
                | "benchmarks"
                | ".aoc"
                | "target"
                | ".cargo-home"
        ) || component.starts_with(".env")
            || component.contains(".local.")
    });
    let generic_data = [
        ".txt",
        ".csv",
        ".json",
        ".log",
        ".zip",
        ".gz",
        ".profraw",
        ".profdata",
        ".data",
        ".out",
        ".svg",
        ".png",
    ]
    .iter()
    .any(|extension| filename.ends_with(extension));
    !reserved
        && !filename.starts_with("perf.data")
        && !filename.starts_with("callgrind.out")
        && !filename.starts_with("massif.out")
        && !filename.starts_with("heaptrack.")
        && !["puzzle-input.", "answers.", "session-cookie."]
            .iter()
            .any(|prefix| filename.starts_with(prefix))
        && (!generic_data || lower.starts_with("tests/fixtures/"))
}

pub(super) fn audit(root: &Path) -> Result<()> {
    let index = git(root, &["ls-files", "--stage", "-z"])?;
    for entry in index.split_terminator('\0') {
        let (metadata, path) = entry.split_once('\t').ok_or("unexpected Git index entry")?;
        let mode = metadata.split_ascii_whitespace().next().unwrap_or_default();
        if !matches!(mode, "100644" | "100755") || !permitted_path(path) {
            return Err(format!("prohibited tracked path or special file: {path:?}").into());
        }
    }
    // Use quiet mode: diagnostics should never quote the matched content.
    let status = Command::new("git").current_dir(root).args([
        "grep", "--cached", "-q", "-I", "-E",
        r#"<article[[:space:]]+class="day-desc"|-----BEGIN (OPENSSH|RSA|EC|DSA|ENCRYPTED) PRIVATE KEY-----|gh[pousr]_[[:alnum:]]{36,}|github_pat_[[:alnum:]_]{70,}"#,
        "--",
    ]).status()?;
    match status.code() {
        Some(1) => Ok(()),
        Some(0) => Err("tracked content has a common credential or copied puzzle HTML marker; inspect the index locally".into()),
        _ => Err(format!("Git could not scan the index: {status}").into()),
    }
}

pub(super) fn install_hook(root: &Path) -> Result<()> {
    let path = git(
        root,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "hooks/pre-commit",
        ],
    )?;
    let path = Path::new(path.trim_end());
    fs::create_dir_all(path.parent().ok_or("Git hook path has no parent")?)?;
    let mut source = fs::File::open(std::env::current_exe()?)?;
    let permissions = source.metadata()?.permissions();
    let mut destination = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|error| format!("could not create {}: {error}", path.display()))?;
    let result = std::io::copy(&mut source, &mut destination)
        .and_then(|_| destination.set_permissions(permissions));
    if let Err(error) = result {
        drop(destination);
        fs::remove_file(path)?;
        return Err(error.into());
    }
    println!("Installed tracked-path audit as {}", path.display());
    Ok(())
}

fn verify_dependencies(root: &Path, name: &str, own_version: &str, annual: bool) -> Result<()> {
    let lock = fs::read_to_string(root.join("Cargo.lock"))?;
    let packages: Vec<_> = lock.split("\n[[package]]").skip(1).collect();
    if packages.len() != if annual { 2 } else { 1 } {
        return Err("Cargo.lock contains unexpected packages".into());
    }
    let mut dependency = None;
    let mut found_own = false;
    for package in packages {
        let package_name = field(package, "name")?;
        let package_version = field(package, "version")?;
        if package_name == name
            && package_version == own_version
            && field(package, "source").is_err()
        {
            found_own = true;
            continue;
        }
        if !annual
            || package_name != "aoc-rust"
            || package_version != project::framework_version(root)?
        {
            return Err(format!("unexpected dependency {package_name} {package_version}").into());
        }
        let source = field(package, "source")?;
        let (pin, resolved) = source
            .strip_prefix(LOCK_SOURCE)
            .and_then(|value| value.split_once('#'))
            .ok_or("framework dependency must use its canonical Git URL and a revision pin")?;
        if pin != resolved || !revision(pin) {
            return Err(
                "framework dependency pin and resolved revision must be identical full commit SHAs"
                    .into(),
            );
        }
        if package_version != env!("CARGO_PKG_VERSION") {
            return Err(
                format!("run verify with the pinned framework CLI v{package_version}").into(),
            );
        }
        dependency = Some(format!("aoc-rust v{package_version}"));
    }
    if !found_own || (annual && dependency.is_none()) {
        return Err("Cargo.lock does not contain the expected package and framework pin".into());
    }

    let tree = output(cargo().current_dir(root).args([
        "tree",
        "--locked",
        "--offline",
        "--target",
        "all",
        "--edges",
        "normal,build,dev",
        "--prefix",
        "none",
    ]))?;
    let local = format!("{name} v{own_version} (");
    if tree
        .lines()
        .filter(|line| !line.trim().is_empty())
        .any(|line| {
            !line.starts_with(&local)
                && !dependency.as_ref().is_some_and(|dep| {
                    line.strip_prefix(dep)
                        .is_some_and(|suffix| suffix.starts_with(&format!(" ({FRAMEWORK}?rev=")))
                })
        })
    {
        return Err("Cargo resolved a dependency outside the allowed package set".into());
    }
    Ok(())
}

fn notes(root: &Path, version: &str) -> Result<String> {
    let changelog = fs::read_to_string(root.join("CHANGELOG.md"))?;
    let heading = format!("## {version}");
    let mut lines = changelog
        .lines()
        .skip_while(|line| line.trim() != heading)
        .skip(1);
    let body = lines
        .by_ref()
        .take_while(|line| !line.starts_with("## "))
        .collect::<Vec<_>>()
        .join("\n");
    if body.trim().is_empty() {
        return Err(format!("CHANGELOG.md needs a nonempty {heading:?} section").into());
    }
    Ok(body.trim().to_owned())
}

struct Checked {
    name: String,
    version: String,
    notes: String,
}

fn verify_repository(root: &Path) -> Result<Checked> {
    let tracked_root = fs::canonicalize(git(root, &["rev-parse", "--show-toplevel"])?.trim())?;
    if tracked_root != fs::canonicalize(root)? {
        return Err("run this command from the Git repository root".into());
    }
    audit(root)?;
    let manifest = fs::read_to_string(root.join("Cargo.toml"))?;
    let package = package_section(&manifest)?;
    let name = field(package, "name")?;
    let own_version = field(package, "version")?;
    if !version(own_version) || field(package, "license")? != "MIT OR Apache-2.0" {
        return Err("Cargo.toml requires a stable MAJOR.MINOR.PATCH and dual SPDX license".into());
    }
    let annual = name != "aoc-rust";
    if annual && !name.starts_with("advent-of-code-") {
        return Err("expected a framework or annual Cargo package".into());
    }
    for file in [
        "LICENSE-MIT",
        "LICENSE-APACHE",
        "rust-toolchain.toml",
        "flake.lock",
    ] {
        if !root.join(file).is_file() {
            return Err(format!("missing {file}").into());
        }
    }
    let notes = notes(root, own_version)?;
    verify_dependencies(root, name, own_version, annual)?;
    if annual {
        project::validate(root)?;
        project::readme(root, true)?;
        if project::release(root)? != own_version {
            return Err("annual progress release and package version differ".into());
        }
    }
    Ok(Checked {
        name: name.to_owned(),
        version: own_version.to_owned(),
        notes,
    })
}

pub(super) fn verify(root: &Path) -> Result<()> {
    let checked = verify_repository(root)?;
    println!(
        "Verified {} v{} dependencies, tracked paths and release configuration",
        checked.name, checked.version
    );
    Ok(())
}

fn repository(root: &Path, requested: Option<&str>) -> Result<String> {
    let remote = git(root, &["remote", "get-url", "origin"])?;
    let remote = remote.trim();
    let repo = [
        "https://github.com/",
        "git@github.com:",
        "ssh://git@github.com/",
    ]
    .iter()
    .find_map(|prefix| remote.strip_prefix(prefix))
    .ok_or("origin must be a GitHub repository")?;
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    let (owner, name) = repo
        .split_once('/')
        .ok_or("origin needs an owner and repository name")?;
    let valid = |value: &str| {
        !value.is_empty()
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    if !valid(owner) || !valid(name) || requested.is_some_and(|value| value != repo) {
        return Err("--repo must match the GitHub origin OWNER/NAME".into());
    }
    Ok(repo.to_owned())
}

fn remote_tag(root: &Path, tag: &str) -> Result<Option<String>> {
    let reference = format!("refs/tags/{tag}");
    let peeled = format!("{reference}^{{}}");
    let rows = git(
        root,
        &["ls-remote", "--tags", "origin", &reference, &peeled],
    )?;
    let mut direct = None;
    let mut commit = None;
    for row in rows.lines() {
        let (sha, name) = row.split_once('\t').ok_or("invalid remote tag response")?;
        if name == peeled {
            commit = Some(sha.to_owned());
        } else if name == reference {
            direct = Some(sha.to_owned());
        }
    }
    Ok(commit.or(direct))
}

fn successful_run(root: &Path, repo: &str, sha: &str) -> Result<String> {
    let runs =
        format!("repos/{repo}/actions/workflows/ci.yml/runs?head_sha={sha}&branch=main&per_page=1");
    let row = output(Command::new("gh").current_dir(root).args([
        "api",
        &runs,
        "--jq",
        ".workflow_runs[0] | [.head_sha,.status,.conclusion,.event,.html_url] | @tsv",
    ]))?;
    let fields: Vec<_> = row.trim_end().split('\t').collect();
    match fields.as_slice() {
        [
            commit,
            "completed",
            "success",
            "push" | "workflow_dispatch",
            url,
        ] if *commit == sha && url.starts_with("https://github.com/") => Ok((*url).to_owned()),
        _ => Err(format!(
            "CI must succeed on the exact main commit {sha}; GitHub reported {:?}",
            row.trim()
        )
        .into()),
    }
}

pub(super) fn run(root: &Path, requested: Option<&str>, publish: bool) -> Result<()> {
    let checked = verify_repository(root)?;
    let tag = format!("v{}", checked.version);
    let sha = git(root, &["rev-parse", "HEAD"])?;
    let sha = sha.trim();
    if !publish {
        println!("{tag} at {sha}\n\n{}", checked.notes);
        return Ok(());
    }
    if !git(root, &["status", "--porcelain=v1", "--untracked-files=all"])?.is_empty() {
        return Err("release requires a clean working tree and index".into());
    }
    if git(root, &["branch", "--show-current"])?.trim() != "main" || !revision(sha) {
        return Err("release requires a full commit SHA on the main branch".into());
    }
    let repo = repository(root, requested)?;
    if repo
        .rsplit_once('/')
        .is_none_or(|(_, name)| name != checked.name)
    {
        return Err("origin repository and Cargo package must have the same name".into());
    }
    let remote = git(root, &["ls-remote", "origin", "refs/heads/main"])?;
    if remote.trim() != format!("{sha}\trefs/heads/main") {
        return Err("origin/main must equal the local release commit".into());
    }
    let ci = successful_run(root, &repo, sha)?;
    let local_tag = git(root, &["tag", "--list", &tag])?;
    if !local_tag.is_empty()
        && git(root, &["rev-parse", &format!("refs/tags/{tag}^{{commit}}")])?.trim() != sha
    {
        return Err(format!("local tag {tag} names another commit").into());
    }
    match remote_tag(root, &tag)? {
        Some(commit) if commit != sha => {
            return Err(format!("remote tag {tag} names another commit").into());
        }
        Some(_) => {}
        None => {
            if local_tag.is_empty() {
                git(
                    root,
                    &[
                        "tag",
                        "-a",
                        &tag,
                        sha,
                        "-m",
                        &format!("{} {tag}", checked.name),
                    ],
                )?;
            }
            git(
                root,
                &[
                    "push",
                    "origin",
                    &format!("refs/tags/{tag}:refs/tags/{tag}"),
                ],
            )?;
        }
    }
    if remote_tag(root, &tag)?.as_deref() != Some(sha) {
        return Err("published tag could not be verified at the checked commit".into());
    }

    let view = |command: &mut Command| {
        command.current_dir(root).args([
            "release",
            "view",
            &tag,
            "--repo",
            &repo,
            "--json",
            "tagName,isDraft,isPrerelease,url",
            "--jq",
            "[.tagName,.isDraft,.isPrerelease,.url] | @tsv",
        ]);
    };
    let mut check = Command::new("gh");
    view(&mut check);
    if output(&mut check).is_err() {
        let release_notes = format!(
            "{}\n\nVerification: {ci}\n\nInfrastructure and release tooling by Codex under repository-owner authorization.\n",
            checked.notes
        );
        let mut child = Command::new("gh")
            .current_dir(root)
            .args([
                "release",
                "create",
                &tag,
                "--repo",
                &repo,
                "--verify-tag",
                "--title",
                &tag,
                "--notes-file",
                "-",
            ])
            .stdin(Stdio::piped())
            .spawn()?;
        child
            .stdin
            .take()
            .ok_or("release notes pipe unavailable")?
            .write_all(release_notes.as_bytes())?;
        if !child.wait()?.success() {
            return Err(
                "GitHub release publication failed; the verified tag can be reused on retry".into(),
            );
        }
    }
    let mut command = Command::new("gh");
    view(&mut command);
    let record = output(&mut command)?;
    let expected = format!("{tag}\tfalse\tfalse\thttps://github.com/{repo}/releases/tag/{tag}");
    if record.trim() != expected {
        return Err(
            format!("GitHub release readback differed from {expected:?}: {record:?}").into(),
        );
    }
    println!("Verified {tag} at {sha}\nhttps://github.com/{repo}/releases/tag/{tag}\n{ci}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repository_paths_disallow_private_data_and_accept_only_explicit_exceptions() {
        for path in [
            "inputs/day01.txt",
            "Inputs/day01",
            "docs/input.txt",
            "profiles/x",
            "benchmarks/run.json",
            "docs/day01.local.md",
            ".envrc",
        ] {
            assert!(!permitted_path(path), "{path}");
        }
        for path in [
            "inputs/.gitignore",
            "benchmarks/README.md",
            "src/input.rs",
            "tests/fixtures/synthetic.txt",
            "flake.lock",
        ] {
            assert!(permitted_path(path), "{path}");
        }
    }

    #[test]
    fn stable_versions_and_full_revisions_are_unambiguous() {
        for invalid in ["v1.0.0", "1.2", "01.0.0", "1.0.0-rc.1"] {
            assert!(!version(invalid));
        }
        assert!(version("1.0.0"));
        assert!(revision("0123456789abcdef0123456789abcdef01234567"));
        assert!(!revision("0123456789abcdef"));
    }
}
