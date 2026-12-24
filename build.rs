fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    // SDL3 is linked only for device discovery (same library scrcpy itself uses).
    // Resolve it through pkg-config, which is set up by `nix develop` and the flake package.
    let out = std::process::Command::new("pkg-config")
        .args(["--libs", "sdl3"])
        .output();

    let out = match out {
        Ok(out) if out.status.success() => out,
        Ok(out) => {
            panic!(
                "pkg-config failed for sdl3: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        Err(err) => panic!("could not run pkg-config (use `nix develop`): {err}"),
    };

    for token in String::from_utf8_lossy(&out.stdout).split_whitespace() {
        if let Some(dir) = token.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={dir}");
        } else if let Some(lib) = token.strip_prefix("-l") {
            println!("cargo:rustc-link-lib={lib}");
        }
    }
}
