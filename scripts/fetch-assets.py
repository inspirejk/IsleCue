"""Developer-only downloader; never invoked by the application."""
import argparse
import hashlib
import json
import pathlib
import shutil
import tempfile
import urllib.request
import zipfile


def verified(path, asset):
    return (
        path.is_file()
        and path.stat().st_size == asset["bytes"]
        and hashlib.file_digest(path.open("rb"), "sha256").hexdigest() == asset["sha256"]
    )


def download(url, path):
    with urllib.request.urlopen(url, timeout=90) as response, path.open("wb") as dest:
        if not response.geturl().startswith("https://"):
            raise ValueError("Non-HTTPS download")
        shutil.copyfileobj(response, dest)


def main():
    parser = argparse.ArgumentParser(description="Prepare the pinned offline runtime files.")
    parser.add_argument("directory", type=pathlib.Path)
    parser.add_argument("--verify-only", action="store_true")
    args = parser.parse_args()
    assets = json.loads(pathlib.Path(__file__).with_name("assets-lock.json").read_text())
    root = args.directory.resolve()
    with tempfile.TemporaryDirectory(prefix="islecue-assets-") as tmp:
        stage = pathlib.Path(tmp)
        archives = {}
        for i, asset in enumerate(assets):
            relative = pathlib.Path(asset["path"])
            output = root / relative
            if verified(output, asset):
                print(f"OK {relative}")
                continue
            if args.verify_only:
                raise SystemExit(f"Missing or changed: {relative}")
            candidate = stage / f"asset-{i}"
            if "member" in asset:
                url = asset["url"]
                if url not in archives:
                    archives[url] = stage / f"archive-{i}.zip"
                    download(url, archives[url])
                with zipfile.ZipFile(archives[url]) as z:
                    info = z.getinfo(asset["member"])
                    if info.file_size != asset["bytes"]:
                        raise ValueError(f"Unexpected ZIP member size: {relative}")
                    with z.open(info) as src, candidate.open("wb") as dest:
                        shutil.copyfileobj(src, dest)
            else:
                download(asset["url"], candidate)
            if not verified(candidate, asset):
                raise ValueError(f"Hash mismatch: {relative}")
            output.parent.mkdir(parents=True, exist_ok=True)
            # Stage on the destination filesystem, then replace the exact file.
            with tempfile.NamedTemporaryFile(dir=output.parent, delete=False) as f:
                temp = pathlib.Path(f.name)
            try:
                shutil.copyfile(candidate, temp)
                temp.replace(output)
            finally:
                if temp.exists():
                    temp.unlink()
            print(f"OK {relative}")


if __name__ == "__main__":
    main()
