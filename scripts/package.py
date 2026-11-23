"""Package a native build using the Python standard library; never publish externally."""

import argparse
import hashlib
import json
import platform
import plistlib
import shutil
import subprocess
import tarfile
import tempfile
from pathlib import Path


def package(root: Path, binary: Path, output: Path) -> Path:
    system = platform.system()
    architecture = platform.machine().lower()
    if system not in {"Darwin", "Windows", "Linux"}:
        raise ValueError(f"暂不支持打包此系统：{system}")
    if not binary.is_file():
        raise FileNotFoundError(f"找不到发行构建：{binary}；请先运行 cargo build -p jixue --release --locked")
    metadata = cargo_metadata(root)
    version = next(package["version"] for package in metadata["packages"] if package["name"] == "jixue")
    name = f"jixue-{version}-{system.lower()}-{architecture}"
    output.mkdir(parents=True, exist_ok=True)
    suffix = ".zip" if system in {"Darwin", "Windows"} else ".tar.gz"
    archive = output / f"{name}{suffix}"
    if archive.exists() or archive.with_name(archive.name + ".sha256").exists():
        raise FileExistsError(f"输出已存在，请选择空的输出目录：{archive}")

    with tempfile.TemporaryDirectory(prefix="jixue-package-") as temporary:
        staging = Path(temporary) / name
        staging.mkdir()
        for filename in ("LICENSE", "README.md", "README.en.md", "CONTRIBUTING.md", ".rules", ".env.example"):
            shutil.copy2(root / filename, staging / filename)
        shutil.copytree(root / "docs", staging / "docs")
        for crate in ("jixue", "app-clone", "ui", "settings", "auth", "auth-github"):
            destination = staging / "crates" / crate
            destination.mkdir(parents=True)
            for filename in ("README.md", "README.en.md"):
                shutil.copy2(root / "crates" / crate / filename, destination / filename)
        if system == "Darwin":
            contents = staging / "积雪.app" / "Contents"
            executable = contents / "MacOS" / "jixue"
            executable.parent.mkdir(parents=True)
            shutil.copy2(binary, executable)
            executable.chmod(0o755)
            metadata = {
                "CFBundleName": "积雪",
                "CFBundleDisplayName": "积雪",
                "CFBundleIdentifier": "io.github.jixiangup.jixue",
                "CFBundleExecutable": "jixue",
                "CFBundlePackageType": "APPL",
                "CFBundleShortVersionString": version,
                "CFBundleVersion": version,
                "NSHighResolutionCapable": True,
            }
            with (contents / "Info.plist").open("wb") as stream:
                plistlib.dump(metadata, stream)
            subprocess.run(["codesign", "--force", "--sign", "-", str(staging / "积雪.app")], check=True)
            subprocess.run(["ditto", "-c", "-k", "--sequesterRsrc", "--keepParent", str(staging), str(archive)], check=True)
        else:
            executable = staging / ("jixue.exe" if system == "Windows" else "jixue")
            shutil.copy2(binary, executable)
            if system == "Linux":
                executable.chmod(0o755)
                with tarfile.open(archive, "w:gz") as stream:
                    stream.add(staging, arcname=name)
            else:
                shutil.make_archive(str(archive.with_suffix("")), "zip", staging.parent, staging.name)
    digest = hashlib.sha256()
    with archive.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    checksum = digest.hexdigest()
    archive.with_name(archive.name + ".sha256").write_text(f"{checksum}  {archive.name}\n", "utf-8")
    return archive


def cargo_metadata(root: Path) -> dict:
    result = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1", "--locked"],
        cwd=root, capture_output=True, text=True, check=True,
    )
    return json.loads(result.stdout)


def main() -> None:
    root = Path(__file__).resolve().parent.parent
    parser = argparse.ArgumentParser(add_help=False, description="将积雪的本机发行构建打包到 dist/，附带 MIT 协议、说明与 SHA-256 校验文件。")
    parser.add_argument("-h", "--help", action="help", help="显示帮助并退出")
    parser.add_argument("--binary", type=Path, help="已构建的本机可执行文件，默认 target/release/jixue（Windows 为 .exe）")
    parser.add_argument("--output", type=Path, default=root / "dist", help="输出目录，默认仓库 dist/；拒绝覆盖已有分发包")
    arguments = parser.parse_args()
    try:
        target = Path(cargo_metadata(root)["target_directory"])
        binary = arguments.binary or target / "release" / ("jixue.exe" if platform.system() == "Windows" else "jixue")
        archive = package(root, binary.resolve(), arguments.output.resolve())
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        detail = error.stderr if isinstance(error, subprocess.CalledProcessError) and error.stderr else str(error)
        parser.exit(1, f"打包失败：{detail}\n")
    print(f"分发包：{archive}")


if __name__ == "__main__":
    main()
