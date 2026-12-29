"""Generate the browser's resource index and link a user's local asset directory."""
import argparse
import os
from pathlib import Path
import tempfile


def package(source: Path, site: Path) -> int:
    source = source.resolve(strict=True)
    if not source.is_dir():
        raise ValueError(f"not a resource directory: {source}")
    site = site.resolve(strict=True)
    link = site / "Resources"
    if link.resolve() != source and not link.is_symlink() and link.exists():
        raise ValueError(f"refusing to replace existing resource directory: {link}")

    rows = []
    for path in sorted(source.rglob("*")):
        if path.name == ".DS_Store" or not path.is_file():
            continue
        name = path.relative_to(source).as_posix()
        if any(c in name for c in "\t\n\r"):
            raise ValueError(f"resource name cannot be represented in files.txt: {name!r}")
        rows.append(f"{name}\t{path.stat().st_size}\n")
    if not rows:
        raise ValueError(f"resource directory has no files: {source}")

    with tempfile.TemporaryDirectory(prefix=".resources-", dir=site) as raw:
        temp = Path(raw)
        (temp / "files.txt").write_text("".join(rows), encoding="utf-8")
        if link.resolve() != source:
            (temp / "Resources").symlink_to(os.path.relpath(source, site), target_is_directory=True)
            os.replace(temp / "Resources", link)
        os.replace(temp / "files.txt", site / "files.txt")
    return len(rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("site", type=Path)
    args = parser.parse_args()
    try:
        count = package(args.source, args.site)
    except (OSError, ValueError) as error:
        parser.exit(2, f"Could not index resources: {error}\n")
    print(f"Indexed {count} local game resources")


if __name__ == "__main__":
    main()
