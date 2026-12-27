//! Programs linked with the recipe in `README.md` and the crate's `link.ld`: one links as a static
//! executable with no relocation sections, and one carrying LLVM (Low Level Virtual Machine)
//! coverage sections keeps its `.bss` after them in the `data` segment with a zero-fill tail.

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

/// The program the coverage-layout test links: loadable LLVM coverage sections of both kinds, a
/// read-only section that keeps its own name, and a `.bss`.
const COVERAGE_PROGRAM: &str = r#"#![no_std]
#![no_main]

user_mode_runtime::panic_handler!();
user_mode_runtime::program_entry!(start);

#[used]
#[unsafe(link_section = "__llvm_prf_cnts")]
static mut COUNTERS: [u64; 2] = [0x1111_1111_1111_1111; 2];

#[used]
#[unsafe(link_section = "__llvm_prf_data")]
static mut RECORDS: [u64; 2] = [0x2222_2222_2222_2222; 2];

#[used]
#[unsafe(link_section = "__llvm_prf_names")]
static NAMES: [u8; 8] = *b"names\0\0\0";

static mut ZEROED: [u8; 4096] = [0; 4096];

unsafe extern "C" {
    static __start___llvm_prf_cnts: u8;
    static __stop___llvm_prf_cnts: u8;
    static __start___llvm_prf_data: u8;
    static __stop___llvm_prf_data: u8;
    static __start___llvm_prf_names: u8;
    static __stop___llvm_prf_names: u8;
}

fn start(_argument0: u64, _argument1: u64, _argument2: u64) -> ! {
    // SAFETY: this program has one thread, every pointer is to a static of its own, and the
    // `__start` and `__stop` symbols are only addressed, never read.
    unsafe {
        core::ptr::write_volatile(&raw mut COUNTERS[0], 1);
        core::ptr::write_volatile(&raw mut RECORDS[0], 1);
        core::ptr::write_volatile(&raw mut ZEROED[0], 1);
        let _ = core::hint::black_box(core::ptr::read_volatile(&raw const NAMES[0]));
        let _ = core::hint::black_box((
            core::ptr::addr_of!(__start___llvm_prf_cnts),
            core::ptr::addr_of!(__stop___llvm_prf_cnts),
            core::ptr::addr_of!(__start___llvm_prf_data),
            core::ptr::addr_of!(__stop___llvm_prf_data),
            core::ptr::addr_of!(__start___llvm_prf_names),
            core::ptr::addr_of!(__stop___llvm_prf_names),
        ));
    }
    user_mode_runtime::exit()
}
"#;

/// The exact `.cargo/config.toml` the README shows for `x86_64`.
const CARGO_CONFIGURATION: &str = r#"[target.x86_64-unknown-none]
rustflags = ["-C", "relocation-model=static"]
"#;

/// The targets the crate links programs for.
const TARGETS: [&str; 3] = [
    "aarch64-unknown-none-softfloat",
    "riscv64imac-unknown-none-elf",
    "x86_64-unknown-none",
];

/// `ET_EXEC`, the executable file type an image loader maps at its link address.
const EXECUTABLE_TYPE: u16 = 2;

/// `SHT_RELA` and `SHT_REL`, the relocation section types.
const RELOCATION_SECTION_TYPES: [u32; 2] = [4, 9];

/// `SHT_PROGBITS`, a section whose bytes are in the file.
const PROGBITS: u32 = 1;

/// `SHT_NOBITS`, a section that occupies no file space.
const NOBITS: u32 = 8;

/// `SHT_SYMTAB`, the symbol table.
const SYMTAB: u32 = 2;

/// `PT_LOAD`, a loadable program segment.
const PT_LOAD: u32 = 1;

/// Segment permission bits.
const PF_X: u32 = 1;
const PF_W: u32 = 2;
const PF_R: u32 = 4;

/// Section flag bits.
const SHF_WRITE: u64 = 1;
const SHF_ALLOC: u64 = 2;

/// One section header of the ELF (Executable and Linkable Format) file.
struct Section {
    name: String,
    section_type: u32,
    flags: u64,
    virtual_address: u64,
    offset: u64,
    size_bytes: u64,
    link: u32,
    entry_size_bytes: u64,
}

/// One program header of the ELF file.
struct Segment {
    segment_type: u32,
    flags: u32,
    virtual_address: u64,
    file_size_bytes: u64,
    memory_size_bytes: u64,
}

/// The little-endian `u16` at `offset`.
fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
}

/// The little-endian `u32` at `offset`.
fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

/// The little-endian `u64` at `offset`.
fn u64_at(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
}

/// The sections of the 64-bit little-endian ELF file `elf`.
fn sections(elf: &[u8]) -> Vec<Section> {
    let table = u64_at(elf, 40) as usize;
    let entry_size = u16_at(elf, 58) as usize;
    let count = u16_at(elf, 60) as usize;
    let names_index = u16_at(elf, 62) as usize;
    let names_header = &elf[table + names_index * entry_size..];
    let names_offset = u64_at(names_header, 24) as usize;
    let names_size = u64_at(names_header, 32) as usize;
    let names = &elf[names_offset..names_offset + names_size];
    (0..count)
        .map(|index| {
            let header = &elf[table + index * entry_size..];
            let name_offset = u32_at(header, 0) as usize;
            let end = names[name_offset..]
                .iter()
                .position(|&byte| byte == 0)
                .map_or(names.len(), |length| name_offset + length);
            Section {
                name: String::from_utf8_lossy(&names[name_offset..end]).into_owned(),
                section_type: u32_at(header, 4),
                flags: u64_at(header, 8),
                virtual_address: u64_at(header, 16),
                offset: u64_at(header, 24),
                size_bytes: u64_at(header, 32),
                link: u32_at(header, 40),
                entry_size_bytes: u64_at(header, 56),
            }
        })
        .collect()
}

/// The program headers of the 64-bit little-endian ELF file `elf`.
fn segments(elf: &[u8]) -> Vec<Segment> {
    let table = u64_at(elf, 32) as usize;
    let entry_size = u16_at(elf, 54) as usize;
    let count = u16_at(elf, 56) as usize;
    (0..count)
        .map(|index| {
            let header = &elf[table + index * entry_size..];
            Segment {
                segment_type: u32_at(header, 0),
                flags: u32_at(header, 4),
                virtual_address: u64_at(header, 16),
                file_size_bytes: u64_at(header, 32),
                memory_size_bytes: u64_at(header, 40),
            }
        })
        .collect()
}

/// The address of the symbol `wanted` in the ELF file `elf`, if it has one.
fn symbol_virtual_address(elf: &[u8], sections: &[Section], wanted: &str) -> Option<u64> {
    let symtab = sections
        .iter()
        .find(|section| section.section_type == SYMTAB)?;
    let strings = &sections[symtab.link as usize];
    let strings = &elf[strings.offset as usize..(strings.offset + strings.size_bytes) as usize];
    let entry_size = if symtab.entry_size_bytes == 0 {
        24
    } else {
        symtab.entry_size_bytes as usize
    };
    let count = symtab.size_bytes as usize / entry_size;
    for index in 0..count {
        let entry = &elf[symtab.offset as usize + index * entry_size..];
        let name_offset = u32_at(entry, 0) as usize;
        let end = strings[name_offset..]
            .iter()
            .position(|&byte| byte == 0)
            .map_or(strings.len(), |length| name_offset + length);
        if &strings[name_offset..end] == wanted.as_bytes() {
            return Some(u64_at(entry, 8));
        }
    }
    None
}

/// The target's `core` library is present in the toolchain.
fn is_target_installed(target: &str) -> bool {
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = Command::new(rustc)
        .args(["--print", "target-libdir", "--target", target])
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

/// Write the example crate holding `program` into `directory`.
fn write_example(directory: &Path, program: &str) {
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
    fs::write(directory.join("src/main.rs"), program).expect("write the example program");
    fs::write(directory.join(".cargo/config.toml"), CARGO_CONFIGURATION)
        .expect("write the example Cargo configuration");
}

/// Build `program` as the example crate for `target` and return the linked ELF. Returns `None`
/// when the target is not installed.
fn build_example(name: &str, program: &str, target: &str) -> Option<Vec<u8>> {
    if !is_target_installed(target) {
        eprintln!("skipping: the {target} target is not installed; the link-type job installs it");
        return None;
    }
    let scratch = std::env::temp_dir().join(format!(
        "user_mode_runtime-{name}-{}-{target}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&scratch);
    write_example(&scratch, program);

    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args(["build", "--offline", "--target", target])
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
        "the example build for {target} failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let executable = scratch
        .join("target")
        .join(target)
        .join("debug")
        .join("link_type_example");
    let elf = fs::read(&executable).expect("read the built example program");
    let _ = fs::remove_dir_all(&scratch);
    Some(elf)
}

/// The file has a relocation section.
fn has_relocation_section(elf: &[u8]) -> bool {
    sections(elf)
        .iter()
        .any(|section| RELOCATION_SECTION_TYPES.contains(&section.section_type))
}

/// Check where the loadable segments of the coverage program put the four sections.
fn check_segments(target: &str, elf: &[u8], [counters, records, names, bss]: [&Section; 4]) {
    let segments = segments(elf);
    let data_segments: Vec<&Segment> = segments
        .iter()
        .filter(|segment| segment.segment_type == PT_LOAD && segment.flags & PF_W != 0)
        .collect();
    assert_eq!(
        data_segments.len(),
        1,
        "{target}: the program does not have one writable PT_LOAD"
    );
    let data = data_segments[0];
    assert_eq!(
        data.flags & PF_X,
        0,
        "{target}: the data segment is executable"
    );
    assert!(
        data.memory_size_bytes > data.file_size_bytes,
        "{target}: the data segment has no zero-fill tail"
    );
    for (name, section) in [("__llvm_prf_cnts", counters), ("__llvm_prf_data", records)] {
        assert!(
            section.virtual_address >= data.virtual_address
                && section.virtual_address + section.size_bytes
                    <= data.virtual_address + data.file_size_bytes,
            "{target}: {name} is not file-backed in the data segment"
        );
    }
    assert!(
        bss.virtual_address >= data.virtual_address + data.file_size_bytes,
        "{target}: .bss is not in the zero-fill half of the data segment"
    );
    assert!(
        bss.virtual_address + bss.size_bytes <= data.virtual_address + data.memory_size_bytes,
        "{target}: .bss does not lie inside the data segment"
    );
    let loads: Vec<&Segment> = segments
        .iter()
        .filter(|segment| segment.segment_type == PT_LOAD)
        .collect();
    for pair in loads.windows(2) {
        assert!(
            (pair[0].virtual_address + pair[0].memory_size_bytes - 1) / 4096
                < pair[1].virtual_address / 4096,
            "{target}: two PT_LOAD segments share a page"
        );
    }

    let rodata = segments
        .iter()
        .find(|segment| {
            segment.segment_type == PT_LOAD
                && segment.flags & PF_W == 0
                && segment.flags & PF_X == 0
                && segment.flags & PF_R != 0
        })
        .unwrap_or_else(|| panic!("{target}: no read-only PT_LOAD"));
    assert!(
        names.virtual_address >= rodata.virtual_address
            && names.virtual_address + names.size_bytes
                <= rodata.virtual_address + rodata.file_size_bytes,
        "{target}: __llvm_prf_names is not in the read-only segment"
    );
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

    for target in TARGETS {
        let Some(elf) = build_example("type", PROGRAM, target) else {
            continue;
        };
        assert!(
            elf.starts_with(b"\x7fELF"),
            "{target}: the output is not an ELF file"
        );
        let executable_type = u16_at(&elf, 16);
        assert_eq!(
            executable_type, EXECUTABLE_TYPE,
            "{target}: the example program is not an executable: e_type is {executable_type}, not ET_EXEC ({EXECUTABLE_TYPE}); the static relocation model did not reach the build"
        );
        assert!(
            !has_relocation_section(&elf),
            "{target}: the example program carries a relocation section"
        );

        let sections = sections(&elf);
        let allocatable: Vec<&str> = sections
            .iter()
            .filter(|section| section.flags & SHF_ALLOC != 0)
            .map(|section| section.name.as_str())
            .collect();
        assert_eq!(
            allocatable,
            [".text"],
            "{target}: the ordinary program's allocated sections are not just .text"
        );
        let segments = segments(&elf);
        let loads: Vec<&Segment> = segments
            .iter()
            .filter(|segment| segment.segment_type == PT_LOAD)
            .collect();
        assert_eq!(
            loads.len(),
            1,
            "{target}: the ordinary program does not have one PT_LOAD"
        );
        assert_eq!(
            loads[0].flags,
            PF_R | PF_X,
            "{target}: the ordinary program's single segment is not read and execute"
        );
        assert_eq!(
            loads[0].file_size_bytes, loads[0].memory_size_bytes,
            "{target}: the ordinary program's segment gained a zero-fill tail"
        );
    }
}

#[test]
#[cfg_attr(
    miri,
    ignore = "spawns cargo for a bare-metal target, which Miri isolation refuses"
)]
fn the_coverage_sections_are_placed_before_bss_and_keep_a_zero_fill_tail() {
    for target in TARGETS {
        let Some(elf) = build_example("coverage", COVERAGE_PROGRAM, target) else {
            continue;
        };
        let sections = sections(&elf);
        let find = |name: &str| {
            sections
                .iter()
                .find(|section| section.name == name)
                .unwrap_or_else(|| panic!("{target}: no `{name}` section"))
        };
        let counters = find("__llvm_prf_cnts");
        let records = find("__llvm_prf_data");
        let names = find("__llvm_prf_names");
        let bss = find(".bss");
        assert_eq!(
            counters.section_type, PROGBITS,
            "{target}: __llvm_prf_cnts is not PROGBITS"
        );
        assert_eq!(
            records.section_type, PROGBITS,
            "{target}: __llvm_prf_data is not PROGBITS"
        );
        assert_eq!(
            names.section_type, PROGBITS,
            "{target}: __llvm_prf_names is not PROGBITS"
        );
        assert_eq!(bss.section_type, NOBITS, "{target}: .bss is not NOBITS");
        for (name, section) in [("__llvm_prf_cnts", counters), ("__llvm_prf_data", records)] {
            assert_ne!(
                section.flags & SHF_WRITE,
                0,
                "{target}: {name} is not writable"
            );
            assert!(section.size_bytes > 0, "{target}: {name} is empty");
            assert!(
                section.virtual_address + section.size_bytes <= bss.virtual_address,
                "{target}: {name} does not lie before .bss"
            );
        }
        assert_eq!(
            names.flags & SHF_WRITE,
            0,
            "{target}: __llvm_prf_names is writable"
        );
        assert!(
            names.flags & SHF_ALLOC != 0,
            "{target}: __llvm_prf_names is not allocated"
        );

        check_segments(target, &elf, [counters, records, names, bss]);

        for (name, section) in [
            ("__llvm_prf_cnts", counters),
            ("__llvm_prf_data", records),
            ("__llvm_prf_names", names),
        ] {
            let start_symbol = format!("__start_{name}");
            let stop_symbol = format!("__stop_{name}");
            let start = symbol_virtual_address(&elf, &sections, &start_symbol)
                .unwrap_or_else(|| panic!("{target}: no `{start_symbol}` symbol"));
            let stop = symbol_virtual_address(&elf, &sections, &stop_symbol)
                .unwrap_or_else(|| panic!("{target}: no `{stop_symbol}` symbol"));
            assert_eq!(
                start, section.virtual_address,
                "{target}: {start_symbol} does not start {name}"
            );
            assert_eq!(
                stop,
                section.virtual_address + section.size_bytes,
                "{target}: {stop_symbol} does not end {name}"
            );
        }
    }
}
