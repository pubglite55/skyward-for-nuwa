use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The compiler that builds the hook the browser's WebKit loads before its
/// own libraries: the one cargo-ndk names where it does, and otherwise the
/// Android NDK's own, looked for where the NDK says it is, since a plain
/// clang on the build machine has no Android sysroot to link against.
fn compiler() -> (String, bool) {
    if let Ok(cc) = env::var("CC_aarch64_linux_android") {
        return (cc, true);
    }
    if let Ok(linker) = env::var("CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER") {
        return (linker, true);
    }
    for ndk in ["ANDROID_NDK_HOME", "ANDROID_NDK_ROOT", "ANDROID_NDK"] {
        let Ok(root) = env::var(ndk) else { continue };
        let prebuilt = Path::new(&root).join("toolchains/llvm/prebuilt");
        let Ok(entries) = std::fs::read_dir(&prebuilt) else {
            continue;
        };
        for entry in entries.flatten() {
            let bin = entry.path().join("bin");
            for name in [
                "aarch64-linux-android30-clang",
                "aarch64-linux-android21-clang",
            ] {
                let candidate = bin.join(name);
                if candidate.exists() {
                    return (candidate.to_string_lossy().into_owned(), true);
                }
            }
        }
    }
    (env::var("CC").unwrap_or_else(|_| "clang".into()), false)
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/wpe_hook.c");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android")
        || env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("aarch64")
    {
        return;
    }

    let (cc, android) = compiler();
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR set by Cargo"));
    let out_so = out_dir.join("libskyward_wpe_hook.so");

    let mut cmd = Command::new(&cc);
    if !android {
        cmd.args([
            "--target=aarch64-linux-gnu",
            "-fuse-ld=/usr/bin/aarch64-linux-gnu-ld",
        ]);
    }
    let status = cmd
        .args([
            "-shared",
            "-nostdlib",
            "-fPIC",
            "-O2",
            "-Wl,-z,max-page-size=4096,--allow-shlib-undefined",
            "-s",
            "-o",
        ])
        .arg(&out_so)
        .arg("src/wpe_hook.c")
        .status()
        .unwrap_or_else(|e| panic!("failed to invoke {cc} for wpe_hook.c: {e}"));
    assert!(status.success(), "{cc} failed compiling src/wpe_hook.c");
}
