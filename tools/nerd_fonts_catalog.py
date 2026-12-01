"""Rebuild WTE's offline catalog. Requires Python 3.11+, fontTools, curl, xz and ImageMagick.

Run from the repository root with a cache directory as the only argument. Archives
are fetched from the release linked by the official downloads page. Review any
release change and update RELEASE in src/fonts.rs before shipping the catalog.
"""
import hashlib
import html
import json
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path, PurePosixPath

from fontTools.ttLib import TTFont

SITE = "https://www.nerdfonts.com/font-downloads"
REPO = "ryanoasis/nerd-fonts"
DEST = Path("assets/nerd-fonts")
STYLE = re.compile(r"-(Regular|Book|Medium|Bold|Italic|Oblique|BoldItalic|BoldOblique)\.(otf|ttf)$")
# Some upstream archives contain multiple families or variants. Pick a representative
# face for the shared preview and one-click install. The UI also links the full ZIP.
PREFERRED = {
    "BigBlueTerminal": "BigBlueTermPlus", "Meslo": "MesloLGSNerd", "Gohu": "GohuFont14",
    "MPlus": "M+1Code", "Noto": "NotoSansMNerd", "Monaspace": "MonaspiceNeNerd",
    "Monoid": "MonoidNerd", "Recursive": "RecMonoLinear", "ZedMono": "ZedMonoNerd",
    "ProggyClean": "ProggyCleanNerd", "ProFont": "ProFontWindows", "iA-Writer": "iMWritingMono",
    "OpenDyslexic": "OpenDyslexicM", "D2Coding": "D2KodingLigature",
    "IosevkaTerm": "IosevkaTermNerd", "JetBrainsMono": "JetBrainsMonoNerd",
}


def curl(url, *args):
    return subprocess.check_output(["curl", "--disable", "-fsSL", "--retry", "2", url, *args])


def sha256(file):
    with file.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def packages():
    catalog = []
    blocks = curl(SITE).decode().split('<a href="https://github.com/' + REPO + '/releases/download/')
    for block in blocks[1:]:
        match = re.match(r'(v[\d.]+)/([\w+-]+)\.zip" class="font-preview".*?nerd-font-invisible-text">\s*(.*?)\s*</span>', block, re.S)
        if match:
            version, pack, label = match.groups()
            alias = re.search(r'(?:Original|Reserved) Font Name:</strong> ([^<]+)', block)
            catalog.append((version, pack, label, html.unescape(alias[1]) if alias else pack))
    versions = {item[0] for item in catalog}
    if len(versions) != 1 or len({item[1] for item in catalog}) != len(catalog):
        raise ValueError("Expected one release and a unique archive for each family")
    version = versions.pop()
    release = json.loads(curl(f"https://api.github.com/repos/{REPO}/releases/tags/{version}"))
    assets = {item["name"]: item for item in release["assets"]}
    return [(pack, label, alias, assets[pack + ".tar.xz"]) for _, pack, label, alias in catalog]


def generate(cache, samples, item):
    pack, label, alias, asset = item
    archive = cache / asset["name"]
    digest = asset["digest"].removeprefix("sha256:")
    if not archive.exists() or sha256(archive) != digest:
        curl(asset["browser_download_url"], "--output", str(archive))
    if sha256(archive) != digest:
        raise ValueError(f"Incorrect release checksum for {pack}")
    with tempfile.TemporaryDirectory(dir=cache) as tmp:
        folder = Path(tmp)
        with subprocess.Popen(["xz", "-dc", "-T2", str(archive)], stdout=subprocess.PIPE) as xz:
            with tarfile.open(fileobj=xz.stdout, mode="r|") as tar:
                for member in tar:
                    name = PurePosixPath(member.name).name
                    if member.isfile() and STYLE.search(name) and "Propo-" not in name:
                        with (folder / name).open("wb") as output:
                            shutil.copyfileobj(tar.extractfile(member), output)
            # tar stops at the end marker, which may precede the archive padding.
            while xz.stdout.read(65536):
                pass
            if xz.wait():
                raise ValueError(f"Cannot decode {archive.name}")
        files = sorted(folder.iterdir())
        regular = min((f for f in files if f.stem.endswith(("-Regular", "-Book", "-Medium"))),
                      key=lambda f: ("NerdFontMono-" not in f.stem,
                                     not f.stem.startswith(PREFERRED.get(pack, "")),
                                     not f.stem.endswith("-Regular"), "NLNerd" in f.stem,
                                     len(f.name), f.name))
        stem = regular.stem.rsplit("-", 1)[0]
        names = [stem + "-" + s + regular.suffix for s in ("Bold", "Italic", "Oblique", "BoldItalic", "BoldOblique")]
        faces = []
        for file in [regular] + [folder / n for n in names if (folder / n).is_file()]:
            with TTFont(file, lazy=True) as font:
                faces.append(dict(file=file.name, style=file.stem.rsplit("-", 1)[1],
                                  full=font["name"].getDebugName(4), sha256=sha256(file), bytes=file.stat().st_size))
        with TTFont(regular) as font:
            legacy = font["name"].getDebugName(1)
            family = font["name"].getDebugName(16) or legacy
            cmap = font.getBestCmap()
            widths = {font["hmtx"].metrics[cmap[c]][0] for c in range(33, 127) if c in cmap}
        symbols = pack == "NerdFontsSymbolsOnly"
        lines = ("          ", "                    ") if symbols else (
            "Aa Bb  0O 1lI  {} [] =>", "git   main     src     main.rs")
        subprocess.run(["magick", "-size", "1000x176", "xc:none", "-font", str(regular), "-fill", "white",
                        "-pointsize", "56", "-annotate", "+4+63", lines[0], "-pointsize", "38", "-annotate",
                        "+4+145", lines[1], "-strip", str(samples / (pack + ".png"))], check=True)
        return dict(label=label, alias=alias, pack=pack, bytes=asset["size"], sha256=digest,
                    classic_family=legacy, family=family, faces=faces, symbol_only=symbols,
                    proportional=len(widths) > 1 and not symbols)


def main(cache):
    cache.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=cache) as directory:
        samples = Path(directory)
        with ThreadPoolExecutor(max_workers=6) as executor:
            catalog = list(executor.map(lambda item: generate(cache, samples, item), packages()))
        with zipfile.ZipFile(DEST / "specimens.zip", "w") as previews:
            for font in catalog:
                name = font["pack"] + ".png"
                previews.writestr(zipfile.ZipInfo(name), (samples / name).read_bytes())
        (DEST / "catalog.json").write_text(json.dumps(catalog, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
