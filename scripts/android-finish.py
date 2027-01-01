#!/usr/bin/env python3
"""Finish the APK cargo-apk built: what its manifest cannot say, said, and the Java part put in.

cargo-apk (0.10) writes the manifest from crates/app/Cargo.toml, but knows no TV banner
(a TV's home screen showed an empty grey tile) and no service (downloads and the
radio stopped when the person pressed Home, see android/java/.../Working.java and Playing.java), nor that the app's files
stay out of Android's backups. This takes the manifest cargo-apk wrote, adds those, packages it again with the same resources, puts the Java
part in as the package's own code and keeps the native libraries as they were. Then it
aligns the package and signs it with the key given, or leaves it unsigned for a
release, which is signed afterwards with the project's key.

    python3 scripts/android-finish.py target/x86_64-linux-android/debug/apk          # debug key
    python3 scripts/android-finish.py target/release/apk --unsigned --out aligned.apk

Needs ANDROID_HOME, with build-tools 34.0.0 and platforms;android-36, as cargo-apk does.
"""

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RES = os.path.join(ROOT, "packaging", "android", "res")
DEX = os.path.join(ROOT, "crates", "app", "android", "installer.dex")
NS = "http://schemas.android.com/apk/res/android"
A = "{%s}" % NS
# The foreground services, and what each says it is for.
SERVICES = {
    "io.github.andrewgbest.bilby.Working": "dataSync",
    "io.github.andrewgbest.bilby.Playing": "mediaPlayback",
}


def patched(manifest: str) -> bytes:
    """The manifest with the banner, the Java code and the services added. Each is
    added once: finishing a package twice changes nothing more."""
    ET.register_namespace("android", NS)
    tree = ET.parse(manifest)
    root = tree.getroot()
    application = root.find("application")
    if application is None:
        sys.exit(f"{manifest} has no <application>")
    # The TV's home screen shows the banner, on the app and on its activity.
    application.set(A + "banner", "@drawable/banner")
    for activity in application.findall("activity"):
        activity.set(A + "banner", "@drawable/banner")
    # Android copies an app's files to the person's Google account, and to a new phone,
    # unless told not to. Crumpet Market's hold their sign-ins, which are to stay on this
    # device. (The first is for the account and for older Androids; from Android 12 on,
    # some phones move files to a new one all the same, and go by the second.)
    application.set(A + "allowBackup", "false")
    application.set(A + "fullBackupContent", "false")
    application.set(A + "dataExtractionRules", "@xml/data_extraction_rules")
    # The service is Java, so the package now has code of its own: the same file
    # Crumpet Market otherwise loads at run time (src/android.rs).
    application.set(A + "hasCode", "true")
    # Back still reaches the app as a key, which is how its pages and its TV layout go
    # back. An app built for Android 16 is otherwise sent no such key.
    application.set(A + "enableOnBackInvokedCallback", "false")
    for name, kind in SERVICES.items():
        if not any(s.get(A + "name") == name for s in application.findall("service")):
            service = ET.SubElement(application, "service")
            service.set(A + "name", name)
            service.set(A + "exported", "false")
            service.set(A + "foregroundServiceType", kind)
    return ET.tostring(root, encoding="utf-8", xml_declaration=True)


def tool(sdk: str, name: str) -> str:
    path = os.path.join(sdk, "build-tools", os.environ.get("BUILD_TOOLS", "34.0.0"), name)
    if not os.path.exists(path):
        sys.exit(f"No {name} at {path}: install build-tools with sdkmanager.")
    return path


def stripped(data: bytes, work: str) -> bytes:
    """A native library without its debugging information, by the NDK's own tool."""
    ndk = os.environ.get("ANDROID_NDK_ROOT") or sys.exit("Set ANDROID_NDK_ROOT to strip.")
    strip = os.path.join(ndk, "toolchains", "llvm", "prebuilt", "linux-x86_64", "bin", "llvm-strip")
    path = os.path.join(work, "lib.so")
    with open(path, "wb") as f:
        f.write(data)
    subprocess.run([strip, "--strip-debug", path], check=True)
    with open(path, "rb") as f:
        return f.read()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("apk_dir", help="cargo-apk's output folder (holds AndroidManifest.xml and the .apk)")
    parser.add_argument("--apk", default="crumpet-market.apk", help="the package's file name in that folder")
    parser.add_argument("--out", help="where to write the finished package (default: over the one built)")
    parser.add_argument("--unsigned", action="store_true", help="align only; it is signed afterwards")
    parser.add_argument(
        "--strip",
        action="store_true",
        help="strip the native libraries (a debug build's is over a gigabyte); needs ANDROID_NDK_ROOT",
    )
    parser.add_argument("--keystore", default=os.path.expanduser("~/.android/debug.keystore"))
    parser.add_argument("--ks-pass", default="pass:android", help="as apksigner takes it (pass:..., env:...)")
    args = parser.parse_args()

    sdk = os.environ.get("ANDROID_HOME") or sys.exit("Set ANDROID_HOME to the Android SDK.")
    built = os.path.join(args.apk_dir, args.apk)
    manifest = os.path.join(args.apk_dir, "AndroidManifest.xml")
    for needed in (built, manifest, DEX):
        if not os.path.exists(needed):
            sys.exit(f"Missing {needed}")
    out = os.path.abspath(args.out or built)

    with tempfile.TemporaryDirectory() as work:
        text = os.path.join(work, "AndroidManifest.xml")
        with open(text, "wb") as f:
            f.write(patched(manifest))
        jar = os.path.join(sdk, "platforms", "android-36", "android.jar")
        packaged = os.path.join(work, "packaged.apk")
        # The same call cargo-apk makes, with the finished manifest: the resources
        # are compiled again, and the manifest with them.
        subprocess.run(
            [tool(sdk, "aapt"), "package", "-f", "-F", packaged, "-M", text, "-S", RES, "-I", jar],
            check=True,
        )
        # Everything else in the package cargo-apk made (the native libraries above
        # all) comes across as it was stored there: a library kept uncompressed must
        # stay so, for Android to load it from the package.
        made_here = ("AndroidManifest.xml", "resources.arsc", "classes.dex")
        with zipfile.ZipFile(built) as old, zipfile.ZipFile(packaged, "a") as new:
            have = set(new.namelist())
            for item in old.infolist():
                name = item.filename
                if name in made_here or name in have or name.startswith(("res/", "META-INF/")):
                    continue
                data = old.read(name)
                if args.strip and name.startswith("lib/") and name.endswith(".so"):
                    data = stripped(data, work)
                new.writestr(item, data, compress_type=item.compress_type)
            new.write(DEX, "classes.dex", compress_type=zipfile.ZIP_DEFLATED)
        aligned = os.path.join(work, "aligned.apk")
        subprocess.run([tool(sdk, "zipalign"), "-f", "-p", "4", packaged, aligned], check=True)
        if not args.unsigned:
            subprocess.run(
                [tool(sdk, "apksigner"), "sign", "--ks", args.keystore, "--ks-pass", args.ks_pass, aligned],
                check=True,
            )
        shutil.copyfile(aligned, out)
    print(f"Finished {out}")


if __name__ == "__main__":
    main()
