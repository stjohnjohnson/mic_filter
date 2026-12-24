"""Locate generated icons from the build that produced the application."""
import argparse
import json
from pathlib import Path


def from_build_log(path):
    outputs = {}
    packages = set()
    finished = False
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        if not line.startswith("{"):
            continue
        event = json.loads(line)
        if event.get("reason") == "build-finished":
            if not event["success"]:
                raise ValueError("Cargo build failed; refusing to use its artifacts")
            finished = True
        if event.get("reason") == "build-script-executed":
            outputs[event["package_id"]] = Path(event["out_dir"]) / "icons"
        target = event.get("target", {})
        if (event.get("reason") == "compiler-artifact"
                and target.get("name") == "mic_filter" and "bin" in target.get("kind", [])):
            packages.add(event["package_id"])
    if not finished or len(packages) != 1:
        raise ValueError("Expected a successful Mic Processor Cargo build log")
    output = outputs.get(packages.pop())
    if output is None or not (output / "app/mic-processor.icns").is_file():
        raise ValueError("Generated icons are missing; rebuild the application")
    return output.resolve()


def add_arguments(parser):
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--build-log", type=Path, help="Cargo JSON output from the application build")
    group.add_argument("--icons-dir", type=Path, help="explicit Cargo OUT_DIR/icons directory")


def resolve(args):
    return from_build_log(args.build_log) if args.build_log else args.icons_dir.resolve()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    add_arguments(parser)
    print(resolve(parser.parse_args()))
