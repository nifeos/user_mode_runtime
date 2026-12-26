//! A program built with the recipe in `README.md` for `x86_64` links as a static executable.
//!
//! The test writes the example program, its `build.rs` and its `.cargo/config.toml` from
//! `README.md` into a scratch directory outside the repository, builds them for
//! `x86_64-unknown-none`, and reads the file header and section headers of the output. It asserts
//! that the file is `ET_EXEC` and carries no relocation sections.
//!
//! The shared `check` workflow's `tests` job installs no bare-metal target, so the test prints a
//! skip line and returns when `x86_64-unknown-none` is not installed; the `link-type` job in
//! `.github/workflows/ci.yml` installs the target and runs the test.

use std::fs;
use std::path::Path;
use std::process::Command;

/// The exact `build.rs` the README shows.
const BUILD_SCRIPT: &str = r#"fn main() {
    println!("cargo::rustc-link-arg=-Tlink.ld");
}
"#;

/// The exact program source the README shows.
const PROGRAM: &str = r#"#![no_std]
#![no_main]

user_mode_runtime::panic_handler!();
user_mode_runtime::program_entry!(start);

fn start(_argument0: u64, _argument1: u64, _argument2: u64) -> ! {
    user_mode_runtime::exit()
}
"#;

/// The exact `.cargo/config.toml` the README shows for `x86_64`.
const CARGO_CONFIGURATION: &str = r#"[target.x86_64-unknown-none]
rustflags = ["-C", "relocation-model=static"]
"#;

/// The target the recipe builds for.
const TARGET: &str = "x86_64-unknown-none";

/// `ET_EXEC`, the executable file type an image loader maps at its link address.
const EXECUTABLE_TYPE: u16 = 2;

/// `SHT_RELA` and `SHT_REL`, the relocation section types.
const RELOCATION_SECTION_TYPES: [u32; 2] = [4, 9];

/// The target's `core` library is present in the toolchain.
fn is_target_installed() -> bool {
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = Command::new(rustc)
        .args(["--print", "target-libdir", "--target", TARGET])
        .output();
    let Ok(output) = output else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let libdir = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let Ok(entries) = fs::read_dir(&libdir) else {
        return false;
    };
    entries.filter_map(Result::ok).any(|entry| {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        name.starts_with("libcore-") && name.ends_with(".rlib")
    })
}

/// Write the README's example crate into `directory`.
fn write_example(directory: &Path) {
    fs::create_dir_all(directory.join("src")).expect("create the example source directory");
    fs::create_dir_all(directory.join(".cargo"))
        .expect("create the example Cargo configuration directory");
    let manifest = format!(
        "[package]\nname = \"link_type_example\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n\n[dependencies]\nuser_mode_runtime = {{ path = {:?} }}\n",
        env!("CARGO_MANIFEST_DIR")
    );
    fs::write(directory.join("Cargo.toml"), manifest).expect("write the example manifest");
    // The build is offline, and Cargo fetches a locked commit without its tag, so the example
    // needs the lock file to resolve a dependency pinned by `tag`.
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.lock"),
        directory.join("Cargo.lock"),
    )
    .expect("copy the lock file");
    fs::write(directory.join("build.rs"), BUILD_SCRIPT).expect("write the example build script");
    fs::write(directory.join("src/main.rs"), PROGRAM).expect("write the example program");
    fs::write(directory.join(".cargo/config.toml"), CARGO_CONFIGURATION)
        .expect("write the example Cargo configuration");
}

/// The file has a relocation section.
fn has_relocation_section(elf: &[u8]) -> bool {
    let section_offset = u64::from_le_bytes(elf[40..48].try_into().unwrap()) as usize;
    let entry_size = u16::from_le_bytes(elf[58..60].try_into().unwrap()) as usize;
    let entry_count = u16::from_le_bytes(elf[60..62].try_into().unwrap()) as usize;
    (0..entry_count).any(|index| {
        let entry = section_offset + index * entry_size;
        let section_type = u32::from_le_bytes(elf[entry + 4..entry + 8].try_into().unwrap());
        RELOCATION_SECTION_TYPES.contains(&section_type)
    })
}

#[test]
#[cfg_attr(
    miri,
    ignore = "spawns cargo for a bare-metal target, which Miri isolation refuses"
)]
fn the_example_program_links_as_an_executable_with_no_relocations() {
    let readme = include_str!("../README.md");
    assert!(
        readme.contains(BUILD_SCRIPT),
        "README.md's build.rs block differs from the fixture"
    );
    assert!(
        readme.contains(PROGRAM),
        "README.md's program block differs from the fixture"
    );
    assert!(
        readme.contains(CARGO_CONFIGURATION),
        "README.md's x86_64 .cargo/config.toml block differs from the fixture"
    );

    if !is_target_installed() {
        eprintln!("skipping: the {TARGET} target is not installed; the link-type job installs it");
        return;
    }

    let scratch = std::env::temp_dir().join(format!(
        "user_mode_runtime-link-type-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&scratch);
    write_example(&scratch);

    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args(["build", "--offline", "--target", TARGET])
        .current_dir(&scratch)
        .env("CARGO_TARGET_DIR", scratch.join("target"))
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTC_WRAPPER")
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .output()
        .expect("run cargo for the example program");
    assert!(
        output.status.success(),
        "the example build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let executable = scratch
        .join("target")
        .join(TARGET)
        .join("debug")
        .join("link_type_example");
    let elf = fs::read(&executable).expect("read the built example program");
    let _ = fs::remove_dir_all(&scratch);

    assert!(elf.starts_with(b"\x7fELF"), "the output is not an ELF file");
    let executable_type = u16::from_le_bytes(elf[16..18].try_into().unwrap());
    assert_eq!(
        executable_type, EXECUTABLE_TYPE,
        "the example program is not an executable: e_type is {executable_type}, not ET_EXEC ({EXECUTABLE_TYPE}); the static relocation model did not reach the build"
    );
    assert!(
        !has_relocation_section(&elf),
        "the example program carries a relocation section"
    );
}
