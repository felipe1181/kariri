"""Grades answers to the tasks: python3 evals/grade.py <folder with 01.kri, 02.kri, ...>"""

import re
import subprocess
import sys
from pathlib import Path

TASKS = Path(__file__).with_name("tasks.md")


def required_lines() -> dict[str, str]:
    """The line that each task requires, by task number."""
    return dict(re.findall(r"^### (\d\d) .*\n`(.+)`$", TASKS.read_text(), re.MULTILINE))


def problem(answer: Path, required: str) -> str | None:
    """What is wrong with an answer, or None."""
    if not answer.is_file():
        return "no answer"
    source = " ".join(answer.read_text().split())
    if required not in source:
        return f"missing `{required}`"
    check = subprocess.run(
        ["cargo", "run", "--quiet", "--", "check", answer], capture_output=True, text=True
    )
    return check.stderr.strip() if check.returncode else None


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    folder = Path(sys.argv[1])
    tasks = required_lines()
    solved = 0
    for number, required in tasks.items():
        found = problem(folder / f"{number}.kri", required)
        solved += found is None
        print(f"{number} {found or 'ok'}")
    print(f"{solved} of {len(tasks)} solved")


if __name__ == "__main__":
    main()
