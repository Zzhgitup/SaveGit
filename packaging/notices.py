"""Maintainer utility. Run after npm ci with cargo-about 0.9.3 on PATH.

Usage: python packaging/notices.py path/to/microsoft.web.webview2.1.0.3800.47.nupkg
No license tools or Python installation are required to build SaveGit.
"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
from zipfile import ZipFile


def run(*command):
    return subprocess.check_output(command, encoding="utf-8")


def dependencies(package, target):
    tree = run("cargo", "tree", "--locked", "--target", target, "-p", package,
               "--edges", "normal", "--prefix", "none")
    return {" ".join(line.split()[:2]) for line in tree.splitlines()}


def notices(webview):
    expected = "56c9f26bdd07916a2d1949fb58a5c7e434dfa1173577dca879206050c4e718db"
    if hashlib.sha256(webview.read_bytes()).hexdigest() != expected:
        raise ValueError("Wrong Microsoft.Web.WebView2 package")
    yield "SaveGit — third-party software notices"
    yield ("Rust components are listed with their locked versions. The corresponding "
           "unmodified source archives, including MPL-2.0 sources, are available at\n"
           "https://crates.io/api/v1/crates/<name>/<version>/download")
    yield "Lucide and Feather icons\nhttps://lucide.dev"
    yield Path("ui/node_modules/lucide-static/LICENSE").read_text(encoding="utf-8")
    yield "Microsoft Edge WebView2 Loader 1.0.3800.47\nhttps://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47"
    with ZipFile(webview) as package:
        for file in ["LICENSE.txt", "NOTICE.txt"]:
            yield package.read(file).decode("utf-8-sig")
    yield "Rust standard library\nhttps://github.com/rust-lang/rust"
    root = Path(run("rustc", "--print", "sysroot").strip())
    mit = (root / "share/doc/rust/licenses/MIT.txt").read_text(encoding="utf-8")
    yield mit.replace("<year> <copyright holders>", "The Rust Project Developers")

    packages = dependencies("savegit", "x86_64-pc-windows-msvc")
    packages.update(dependencies("savegit-ui", "wasm32-unknown-unknown"))
    packages = {p for p in packages if not p.startswith("savegit")}
    about = json.loads(run("cargo-about", "generate", "--workspace", "--locked",
                           "--offline", "-c", "packaging/about.toml", "--format", "json"))
    included = set()
    for license in about["licenses"]:
        names = []
        text = license["text"]
        for item in license["used_by"]:
            crate = item["crate"]
            name = crate["name"] + " v" + crate["version"]
            if name not in packages:
                continue
            included.add(name)
            if "<copyright holders>" in text:
                authors = [a.split("<")[0].strip() for a in crate["authors"]]
                name += " — " + (", ".join(filter(None, authors)) or "project contributors")
            names.append(name)
        if not names:
            continue
        yield "-" * 72 + "\n" + license["name"] + "\n" + "\n".join(sorted(names))
        yield text.replace("<year> <copyright holders>", "the respective authors and contributors listed above")
    if packages - included:
        raise ValueError(f"Missing licenses for {packages - included}")


if __name__ == "__main__":
    archive = Path(sys.argv[1]).resolve()
    os.chdir(Path(__file__).resolve().parents[1])
    output = "\n\n".join(part.strip() for part in notices(archive))
    output = "\n".join(line.rstrip() for line in output.splitlines()) + "\n"
    Path("THIRD_PARTY_NOTICES.txt").write_text(output, encoding="utf-8", newline="\n")
