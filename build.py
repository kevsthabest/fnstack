import pathlib, subprocess, hashlib, os
P=pathlib.Path
tc="+nightly-2026-11-20"
def rust(*args):
    return subprocess.check_output(["rustc",tc,*args],text=True).strip()
host=rust("-vV").split("host: ")[1].splitlines()[0]
tools=P(rust("--print","sysroot"))/"lib/rustlib"/host/"bin"
env=dict(os.environ,RUSTFLAGS="-C relocation-model=static -C link-arg=-Tlink.ld -C link-arg=--no-pie")
subprocess.run(["cargo",tc,"build","--release","-Zbuild-std=core","-Zbuild-std-features=compiler-builtins-mem","-Zjson-target-spec","--target","dos.json"],env=env,check=True)
elf="target/dos/release/fnstack"
subprocess.run([tools/"llvm-objcopy","-O","binary",elf,"FNSTACK.COM"],check=True)
b=P("FNSTACK.COM").read_bytes()
print(len(b),hashlib.sha256(b).hexdigest())
subprocess.run([tools/"llvm-objcopy","-O","binary","target/dos/release/fnprobe","FNPROBE.COM"],check=True)
subprocess.run([tools/"llvm-objcopy","-O","binary","target/dos/release/fntime","FNTIME.COM"],check=True)
env_upper=dict(env,RUSTFLAGS=env["RUSTFLAGS"]+" -C link-arg=--defsym=UPPER=1")
subprocess.run(["cargo",tc,"build","--release","--features","upper","--bin","fnstack","-Zbuild-std=core","-Zbuild-std-features=compiler-builtins-mem","-Zjson-target-spec","--target","dos.json"],env=env_upper,check=True)
subprocess.run([tools/"llvm-objcopy","-O","binary",elf,"FNUPPER.COM"],check=True)
upper=P("FNUPPER.COM").read_bytes()
assert b"FNUPPER" in upper and b"FNUPPER" not in b
print("FNUPPER",len(upper),hashlib.sha256(upper).hexdigest())

nm=subprocess.check_output([tools/"llvm-nm",elf],text=True)
umb=int(next(line.split()[0] for line in nm.splitlines() if line.endswith(" paras")),16)*16
print("FNUPPER resident bytes: UMB",umb,"conventional",191*16,"total",umb+191*16)
