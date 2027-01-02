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

// SPDX-License-Identifier: CPAL-1.0
// The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
// "License"); you may not use this file except in compliance with the License. You may obtain a
// copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
// based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
// use of software over a computer network and provide for limited attribution for the Original
// Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
// Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
// ANY KIND, either express or implied. See the License for the specific language governing rights
// and limitations under the License.
// The Original Code is Tank Field (the original project code by Onikri).
// The Initial Developer of the Original Code is Onikri.
// All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
// All Rights Reserved.
