import pathlib, subprocess, hashlib, os

P = pathlib.Path
tc = "+nightly-2026-11-20"


def rust(*args):
    return subprocess.check_output(["rustc", tc, *args], text=True).strip()


host = rust("-vV").split("host: ")[1].splitlines()[0]
tools = P(rust("--print", "sysroot")) / "lib/rustlib" / host / "bin"
base_flags = (
    "-C relocation-model=static -C link-arg=-Tlink.ld -C link-arg=--no-pie"
    " -Zunstable-options -C panic=immediate-abort -Zlocation-detail=none"
)
target_args = [
    "-Zbuild-std=core",
    "-Zbuild-std-features=compiler-builtins-mem",
    "-Zjson-target-spec",
    "--target",
    "dos.json",
]


def build_variant(out_name, features=None, defsym=None, bin_name="fnstack"):
    flags = base_flags + (f" -C link-arg=--defsym={defsym}=1" if defsym else "")
    env = dict(os.environ, RUSTFLAGS=flags)
    cmd = ["cargo", tc, "build", "--release", "--bin", bin_name]
    if features:
        cmd += ["--features", features]
    cmd += target_args
    subprocess.run(cmd, env=env, check=True)
    elf = f"target/dos/release/{bin_name}"
    subprocess.run([tools / "llvm-objcopy", "-O", "binary", elf, out_name], check=True)
    data = P(out_name).read_bytes()
    nm = subprocess.check_output([tools / "llvm-nm", elf], text=True)
    top_hex = next(line.split()[0] for line in nm.splitlines() if line.endswith(" top"))
    top = int(top_hex, 16)
    print(f"{out_name:12s} {len(data):6d} B  top=0x{top:04x} ({top:5d} B)  {hashlib.sha256(data).hexdigest()}")
    return data, top


low, _ = build_variant("FNSTACK.COM")
lowt, _ = build_variant("FNSTACKT.COM", features="telemetry")
upper, upper_top = build_variant("FNUPPER.COM", features="upper", defsym="UPPER")
uppert, _ = build_variant("FNUPPERT.COM", features="upper,telemetry", defsym="UPPER")

assert b"FNUPPER" in upper and b"FNUPPER" not in low
assert uppert != upper and lowt != low
print("FNUPPER resident bytes: UMB", upper_top, "conventional", 191 * 16, "total", upper_top + 191 * 16)

for tool, out_name in [
    ("fnprobe", "FNPROBE.COM"),
    ("fntime", "FNTIME.COM"),
    ("fndhcp", "FNDHCP.COM"),
    ("fnping", "FNPING.COM"),
    ("fndns", "FNDNS.COM"),
    ("fnftp", "FNFTP.COM"),
    ("fnagentd", "FNAGENTD.COM"),
    ("fnstats", "FNSTATS.COM"),
]:
    env = dict(os.environ, RUSTFLAGS=base_flags)
    subprocess.run(["cargo", tc, "build", "--release", "--bin", tool, *target_args], env=env, check=True)
    elf = f"target/dos/release/{tool}"
    subprocess.run([tools / "llvm-objcopy", "-O", "binary", elf, out_name], check=True)
    data = P(out_name).read_bytes()
    print(f"{out_name:12s} {len(data):6d} B  {hashlib.sha256(data).hexdigest()}")
