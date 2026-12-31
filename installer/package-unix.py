#!/usr/bin/env python3
"""Package DR1XXCode installers for Linux and macOS.

Outputs (into --out, default ./dist):
  DR1XXCode-Linux-<arch>.tar.gz   prebuilt Linux binary + install.sh/uninstall.sh
  DR1XXCode-Linux-Installer.tar.gz  source installer (builds with cargo on the target)
  DR1XXCode-macOS-Installer.tar.gz  macOS installer (builds DR1XXCode.app with cargo)
  SHA256SUMS-unix.txt

Usage:
  python -X utf8 installer/package-unix.py --linux-bin <path to Linux DR1XXCode binary>
  python -X utf8 installer/package-unix.py --skip-linux-binary   # source installers only
"""
import argparse
import hashlib
import io
import os
import re
import sys
import tarfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)


def app_version():
    text = open(os.path.join(ROOT, "src", "updater.rs"), encoding="utf-8").read()
    m = re.search(r'pub const APP_VERSION: &str = "([^"]+)"', text)
    return m.group(1) if m else "0.0.0"


def add_bytes(tf, arcname, data, mode=0o644):
    info = tarfile.TarInfo(arcname)
    info.size = len(data)
    info.mode = mode
    info.mtime = 1798761600  # fixed timestamp for reproducible archives
    info.uid = 0
    info.gid = 0
    info.uname = "root"
    info.gname = "root"
    tf.addfile(info, io.BytesIO(data))


def add_text_script(tf, path, arcname, mode=0o755):
    data = open(path, "rb").read().replace(b"\r\n", b"\n")
    add_bytes(tf, arcname, data, mode)


def add_file(tf, path, arcname, mode=0o644):
    data = open(path, "rb").read()
    add_bytes(tf, arcname, data, mode)


def add_dir(tf, arcname):
    info = tarfile.TarInfo(arcname)
    info.type = tarfile.DIRTYPE
    info.mode = 0o755
    info.mtime = 1798761600
    info.uid = 0
    info.gid = 0
    info.uname = "root"
    info.gname = "root"
    tf.addfile(info)


def add_source_tree(tf, prefix):
    """Embed the Rust sources needed to build DR1XXCode on the target OS."""
    add_dir(tf, prefix)
    for name in ("Cargo.toml", "Cargo.lock", "build.rs", "LICENSE", "README.md"):
        add_file(tf, os.path.join(ROOT, name), f"{prefix}/{name}")
    for sub in ("src", "assets", "scripts"):
        base = os.path.join(ROOT, sub)
        add_dir(tf, f"{prefix}/{sub}")
        for dirpath, dirnames, filenames in os.walk(base):
            dirnames.sort()
            filenames.sort()
            rel_dir = os.path.relpath(dirpath, base).replace("\\", "/")
            if rel_dir != ".":
                add_dir(tf, f"{prefix}/{sub}/{rel_dir}")
            for fn in filenames:
                if fn.lower().endswith((".log", ".pdb", ".obj", ".tmp")):
                    continue
                rel = fn if rel_dir == "." else f"{rel_dir}/{fn}"
                add_file(tf, os.path.join(dirpath, fn), f"{prefix}/{sub}/{rel}")


def add_common_docs(tf, prefix):
    add_file(tf, os.path.join(ROOT, "README.md"), f"{prefix}/README.md")
    add_file(tf, os.path.join(ROOT, "LICENSE"), f"{prefix}/LICENSE")


def add_linux_scripts(tf, prefix):
    add_dir(tf, prefix)
    add_text_script(tf, os.path.join(HERE, "linux", "install.sh"), f"{prefix}/install.sh")
    add_text_script(tf, os.path.join(HERE, "linux", "uninstall.sh"), f"{prefix}/uninstall.sh")
    add_file(tf, os.path.join(ROOT, "assets", "DR1XXCode.png"), f"{prefix}/dr1xxcode.png")


def add_macos_scripts(tf, prefix):
    add_dir(tf, prefix)
    add_text_script(tf, os.path.join(HERE, "macos", "install.sh"), f"{prefix}/install.sh")
    add_text_script(tf, os.path.join(HERE, "macos", "install.command"), f"{prefix}/install.command")
    add_text_script(tf, os.path.join(HERE, "macos", "uninstall.command"), f"{prefix}/uninstall.command")
    add_file(tf, os.path.join(ROOT, "assets", "DR1XXCode.icns"), f"{prefix}/DR1XXCode.icns")


def build_tar(path, populate):
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w") as tf:
        populate(tf)
    import gzip
    with open(path, "wb") as f:
        f.write(gzip.compress(buf.getvalue(), compresslevel=9, mtime=1798761600))
    return os.path.getsize(path)


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(ROOT, "dist"))
    ap.add_argument("--linux-bin", default="")
    ap.add_argument("--linux-arch", default="x86_64")
    ap.add_argument("--skip-linux-binary", action="store_true")
    args = ap.parse_args()

    os.makedirs(args.out, exist_ok=True)
    version = app_version()
    print(f"DR1XXCode {version}: packaging unix installers into {args.out}")
    made = []

    # 1. Linux prebuilt tarball
    if not args.skip_linux_binary:
        if not args.linux_bin or not os.path.isfile(args.linux_bin):
            print(f"  ! Linux binary not found ({args.linux_bin!r}); skipping prebuilt tarball")
        else:
            arch = args.linux_arch
            top = f"DR1XXCode-Linux-{arch}"
            out = os.path.join(args.out, f"{top}.tar.gz")
            bin_bytes = open(args.linux_bin, "rb").read()

            def populate(tf):
                add_dir(tf, top)
                add_bytes(tf, f"{top}/DR1XXCode", bin_bytes, 0o755)
                add_linux_scripts(tf, top)
                add_common_docs(tf, top)

            size = build_tar(out, populate)
            print(f"  + {out} ({size / 1e6:.1f} MB)")
            made.append(out)

    # 2. Linux source installer
    out = os.path.join(args.out, "DR1XXCode-Linux-Installer.tar.gz")
    top = "DR1XXCode-Linux-Installer"

    def populate_linux_src(tf):
        add_linux_scripts(tf, top)
        add_common_docs(tf, top)
        add_source_tree(tf, f"{top}/source")

    size = build_tar(out, populate_linux_src)
    print(f"  + {out} ({size / 1e3:.0f} KB)")
    made.append(out)

    # 3. macOS installer (builds the .app from the embedded sources)
    out = os.path.join(args.out, "DR1XXCode-macOS-Installer.tar.gz")
    top = "DR1XXCode-macOS-Installer"

    def populate_mac(tf):
        add_macos_scripts(tf, top)
        add_common_docs(tf, top)
        add_source_tree(tf, f"{top}/source")

    size = build_tar(out, populate_mac)
    print(f"  + {out} ({size / 1e3:.0f} KB)")
    made.append(out)

    sums = os.path.join(args.out, "SHA256SUMS-unix.txt")
    with open(sums, "w", encoding="utf-8", newline="\n") as f:
        for p in made:
            f.write(f"{sha256(p)}  {os.path.basename(p)}\n")
    print(f"  + {sums}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
