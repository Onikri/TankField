use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=CASCLIB_LIB_DIR");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let repository = manifest
        .ancestors()
        .nth(2)
        .expect("hots-game-data must live below the repository root");
    // The program that is given away carries the C runtime inside itself, so CascLib has to be the build made for that runtime.
    let own_runtime = env::var("CARGO_CFG_TARGET_FEATURE").is_ok_and(|all| all.split(',').any(|one| one == "crt-static"));
    let (folder, name) = if own_runtime { ("ReleaseUS", "CascLibRUS") } else { ("ReleaseUD", "CascLibRUD") };
    let library_dir = env::var_os("CASCLIB_LIB_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| repository.join(".native-sdk/vendor/CascLib/bin/CascLib/x64").join(folder));
    let library = library_dir.join(format!("{name}.lib"));
    if !library.is_file() {
        panic!(
            "{name}.lib is missing at {}. Run scripts/build-native.ps1 so the MIT-licensed native dependency is built inside .native-sdk on D:.",
            library.display()
        );
    }

    println!("cargo:rustc-link-search=native={}", library_dir.display());
    // A Rust rlib does not reliably propagate an otherwise unused native
    // static archive to final binary crates on MSVC. `+whole-archive` keeps
    // CascLib's C ABI available at the executable link step.
    println!("cargo:rustc-link-lib=static:+whole-archive={name}");
    println!("cargo:rustc-link-lib=ws2_32");
}
