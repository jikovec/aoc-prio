"""Integration of the host launcher with the real Prio compiler and sandbox."""
import json
from pathlib import Path
import subprocess
import tempfile

FRAMEWORK = Path(__file__).resolve().parents[1]
HEADER = "day\tpart\tstate\tstar\treference\toptimized\ttest\treference_ns\toptimized_ns\tprofile\tvisual\tcomplexity\n"


def invoke(root, *args, success=True):
    result = subprocess.run([str(FRAMEWORK / "aoc"), "--root", str(root), *args],
                            text=True, capture_output=True)
    assert (result.returncode == 0) == success, (args, result.stdout, result.stderr)
    return result.stdout


with tempfile.TemporaryDirectory(prefix="aoc-launcher-test-") as directory:
    root = Path(directory)
    subprocess.run(["git", "init", "-q", root], check=True)
    (root / "event.tsv").write_text("year\t2099\nday\tdate\tparts\n1\t2099-12-01\t2\n")
    (root / "progress.tsv").write_text("release\t0.1.0\nframework\ttest\n" + HEADER +
        "".join(f"1\t{p}\tnot-started\tno\tno\tno\t-\t-\t-\tno\tno\t-\n" for p in (1, 2)))
    (root / "README.md").write_text("<!-- aoc-prio:progress:start -->\n\n<!-- aoc-prio:progress:end -->\n")
    invoke(root, "init", "--day", "1")
    source = root / "days/day01.prio"
    original = source.read_text()
    invoke(root, "init", "--day", "1", success=False)
    assert source.read_text() == original
    (root / "inputs").mkdir()
    private_input = root / "inputs/day01.txt"
    private_input.write_bytes(b"synthetic\r\n")
    invoke(root, "run", "--day", "1", "--part", "1", success=False)
    source.write_text(original.replace('error("part 1 not implemented")', 'return #aoc_lines(text)'))
    assert json.loads(invoke(root, "run", "--day", "1", "--part", "1")) == 1
    (root / "tests").mkdir()
    case = root / "tests/day01.json"
    case.write_text(json.dumps([{"text": "a\nb\n", "part": 1, "expected": 2}]))
    invoke(root, "test", "--day", "1")
    invoke(root, "verify")
    case.write_text(json.dumps([{"text": "a\nb\n", "part": 1, "expected": 3}]))
    invoke(root, "test", "--day", "1", success=False)
    invoke(root, "complete", "--day", "1", "--part", "1", success=False)
    invoke(root, "complete", "--day", "1", "--part", "1", "--confirm-star")
    assert "1/2 confirmed stars; 0/2 verified parts" in invoke(root, "progress")
    subprocess.run(["git", "-C", root, "add", "inputs/day01.txt"], check=True)
    invoke(root, "verify", success=False)
print("launcher integration passed")
