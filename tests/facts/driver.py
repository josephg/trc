"""Builds driver.rs with the libraries of rustc itself."""
import os, subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
V, TRIPLE = "1.101.0", "x86_64-unknown-linux-gnu"


def build(to):
    dev = subprocess.run([f"{HERE}/rustc_dev.sh", V, TRIPLE], check=True, capture_output=True, text=True).stdout.strip()
    lib = subprocess.run(["rustc", f"+{V}", "--print", "sysroot"], check=True, capture_output=True, text=True).stdout.strip() + "/lib"
    subprocess.run(["rustc", f"+{V}", "--edition", "2024", "--cap-lints=allow", f"{HERE}/driver.rs", "-o", to, "-L", dev,
                    f"-Clink-arg=-L{lib}", f"-Clink-arg=-Wl,-rpath,{lib}"], check=True, env={**os.environ, "RUSTC_BOOTSTRAP": "1"})
    return to
