# user_mode_runtime

[![check](https://github.com/nifeos/user_mode_runtime/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/nifeos/user_mode_runtime/actions/workflows/ci.yml?query=branch%3Amain)
[![proofs](https://github.com/nifeos/user_mode_runtime/actions/workflows/proofs.yml/badge.svg?branch=main)](https://github.com/nifeos/user_mode_runtime/actions/workflows/proofs.yml?query=branch%3Amain)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](https://github.com/nifeos/user_mode_runtime#license)
[![minimum Rust version](https://img.shields.io/badge/rust-1.88%2B-blue.svg)](https://github.com/nifeos/user_mode_runtime/blob/main/Cargo.toml)

The runtime a user-mode program of a capability microkernel links. `no_std`, on aarch64 (exception
level 0), riscv64 (U-mode) and `x86_64` (ring 3). It holds the system call wrappers, the entry
macro, the panic handler macro and typed windows over memory the kernel handed the process.

## What it does

- `trap6` is the private six-register trap that every function here that makes a system call uses;
  the machine code in `child_stub` holds its own trap instructions. `send`, `receive`, `call`,
  `exit` and the crate's other system-call wrappers trap through the private `trap_call`, which
  forwards to it. `require` makes no system call: a failed check calls `trap`, which raises a fault.
  `invoke` and the public `raw_system_call` call `trap6` directly, so they share that trap, and no
  wrapper calls `invoke`. Each safe system-call wrapper discharges the trap's safety obligation once
  so a call site does not; `invoke`'s safety obligation rests on its caller, as does
  `raw_system_call`'s.
- `program_entry!` writes the process entry point, `_start`, with the stack alignment each
  architecture expects. `panic_handler!` writes a panic handler that traps.
- `mapped_window::MappedWindow` is one page the kernel handed the process at a fixed virtual address.
  `read_volatile::<T>` and `write_volatile::<T>` make a volatile access and check their bounds; they
  take the sealed `WindowInteger` types, and a misaligned address panics instead of causing
  undefined behavior. `copy_within`, `copy_to_slice` and `copy_from_slice` check their ranges once
  and are not volatile, and `as_slice` and `as_mut_slice` return an ordinary reference, not a
  volatile access.
- The opt-in modules `initial_ramdisk`, `virtual_io`, `entropy`, `socket_frame` and `child_stub` each
  hold one invariant several programs had copied.
- `link.ld` is the link script for the entry registers and link layout,
  `moho_abi::program_start` version 1, which is interface 20
  (`moho_abi::program_start::INTERFACE_ID`) in a program's `INTERFACES` note. `moho_abi`
  ([nifeos/moho_abi](https://github.com/nifeos/moho_abi)) is the contract crate that defines the
  kernel's application binary interface (ABI). `build.rs` copies `link.ld` into `OUT_DIR` and adds
  that directory to the linker search path, so a program links with `-C link-arg=-Tlink.ld` and
  no path.

A wrong argument panics or meets a refusal from the kernel. No safe function reads or writes memory
its type did not promise, with one exception. The calls that change an address space, such as
`map_page_frame`, `address_space_layout_into` and `address_space_remove_page`, are safe, and they can
change it under code that assumed its mappings would stay put. [docs/design.md](docs/design.md)
states why that is a caller's correctness problem rather than a Rust-safety obligation.

[docs/design.md](docs/design.md) carries the design behind each module, and
[docs/time.md](docs/time.md) how each architecture reads the counter, its frequency, the cycle
counter and the current CPU.

## EXAMPLES

`Cargo.toml` sets `publish = false`, so crates.io and docs.rs have no page for the crate. Take it
from this Git repository at a commit you have read:

```toml
[dependencies]
user_mode_runtime = { git = "https://github.com/nifeos/user_mode_runtime", rev = "<commit>" }
```

The `[lints.rust]` line below registers `cfg(kani)`, which `program_entry!` expands in a program's
crate, so the compiler does not warn `unexpected cfg condition name: kani`. A program that names
`moho_abi` constants adds `moho_abi` at the same release tag and with the same features this crate
pins in [Cargo.toml](Cargo.toml), so cargo resolves one copy of `moho_abi`. A `rev` of the same
commit is another source, and cargo then builds two copies.

```toml
[lints.rust]
unexpected_cfgs = { level = "warn", check-cfg = ['cfg(kani)'] }
```

```rust,no_run
use user_mode_runtime::mapped_window::{MappedWindow, PAGE_BYTES};

// SAFETY: the program's wiring maps one read/write page at this address before it runs.
const WINDOW: MappedWindow = unsafe { MappedWindow::new(0x0090_0000, PAGE_BYTES) };

fn main() {
    WINDOW.write_volatile::<u16>(0x080, 7);
    assert_eq!(WINDOW.read_volatile::<u16>(0x080), 7);
}
```

Build a program for one of the three targets. It takes `link.ld` from this crate with a
`build.rs`, and on `x86_64` its `.cargo/config.toml` selects the static relocation model:

```toml
[target.x86_64-unknown-none]
rustflags = ["-C", "relocation-model=static"]
```

Without that setting, `x86_64-unknown-none` defaults to position-independent code: the linker
writes a `DYN` file with `R_X86_64_RELATIVE` entries in `.rela.dyn` that nothing relocates. The
aarch64 and riscv64 targets are static without it. This crate delivers the link script and the
search path, not the relocation model. A `RUSTFLAGS` environment variable replaces this setting, so
add `-C relocation-model=static` to it as well.

```rust,ignore
// build.rs
fn main() {
    println!("cargo::rustc-link-arg=-Tlink.ld");
}
```

```rust,ignore
#![no_std]
#![no_main]

user_mode_runtime::panic_handler!();
user_mode_runtime::program_entry!(start);

fn start(_argument0: u64, _argument1: u64, _argument2: u64) -> ! {
    user_mode_runtime::exit()
}
```

The kernel these programs run under is [nifeos/nife](https://github.com/nifeos/nife). This
repository has no kernel, loader or boot image, so this repository cannot run the example program;
it runs only under a kernel, and nife's manifests pin this crate at the revision they build with.

## What is proven

The `proofs` badge reports the `proofs` workflow on `main`, which runs Kani and the falsification
replay. With no Kani harness in this crate, that workflow verifies nothing here and proves no property
of the crate.

No model checker covers this crate, and this README claims none. Host tests cover the logic that runs
anywhere. They check the window's bounds, alignment and copies, the frame accessors over a heap
page, the reply decoder and the link script's base address. Only the host architecture's child stub
compiles in a host build, so the stub test checks that stub alone. On aarch64 and riscv64 the test
checks the length (eleven instructions) and the last instruction, `svc #0` or `ecall`. On `x86_64`
the test checks the last two bytes (the `syscall` instruction) and the immediate of
`mov esi, SEND`. The system call arms run only in a user-mode process under a kernel, so building
them for all three targets checks them.

A link-type test builds the example program above for each of the three targets with that recipe.
It checks that the file's type is `EXEC`, with no relocation section. It also checks that `.text` is
the only allocated section, in one read and execute segment with no zero-fill tail.

A second link-layout test builds a program with LLVM (Low Level Virtual Machine) coverage sections
and a `.bss`. It checks that `__llvm_prf_cnts` and `__llvm_prf_data` lie before `.bss`, in the
file-backed part of the data segment. It checks that this segment has `p_memsz > p_filesz` and that
no two loadable segments share a page. It checks that `__llvm_prf_names` lies in the read-only
segment. The `__start` and `__stop` symbols must bound each of those three sections. Both tests skip
a target the toolchain lacks.

Some output of a passing run looks alarming, and it means nothing is wrong. `cargo test` reports
some documentation tests as ignored, including the examples for `program_entry!` and
`panic_handler!`, because a doctest links a host executable and those examples define their own
entry point and panic handler. To run Kani, install it with `cargo install --locked kani-verifier`
and `cargo kani setup`. `cargo kani` prints `use of an unstable feature` warnings for
Kani's own `register_tool` attribute and then reports no proof harnesses; the crate has none.

## Building and testing

On a clean host, install Rust with [rustup](https://rustup.rs) and a C toolchain for the linker
`cc` (on Ubuntu, `build-essential`), then add the three bare-metal targets:

```sh
sudo apt-get update && sudo apt-get install -y build-essential
rustup target add x86_64-unknown-none aarch64-unknown-none-softfloat riscv64imac-unknown-none-elf
```

Then run the host tests and build the library for the three targets:

```sh
cargo test                                      # host tests: bounds and alignment checks, frames, stubs
cargo build --lib --target x86_64-unknown-none
cargo build --lib --target aarch64-unknown-none-softfloat
cargo build --lib --target riscv64imac-unknown-none-elf
```

Build the interface documentation with `cargo doc --no-deps --target x86_64-unknown-none` and open
`target/x86_64-unknown-none/doc/user_mode_runtime/index.html`, or add `--open` to open it directly.

## Falsifications

`host-falsifications/` holds the patch that breaks
`inter_process_communication::tests::a_capability_receive_reads_words_1_and_2_from_x2_and_x5`.
Apply it, run the test and see it fail with `left: 7` and `right: 11`, then revert it:

```sh
git apply host-falsifications/inter_process_communication.tests.a_capability_receive_reads_words_1_and_2_from_x2_and_x5.patch
cargo test a_capability_receive_reads_words_1_and_2_from_x2_and_x5
git apply -R host-falsifications/inter_process_communication.tests.a_capability_receive_reads_words_1_and_2_from_x2_and_x5.patch
```

`git apply -R` restores the source, and `cargo test` passes again.

## BUGS

- Nothing here runs a system call on the host; building the arms for all three targets and the
  kernel's own boot tests check them.
- A program with its own panic handler does not invoke `panic_handler!`; the macro ignores the panic
  information because a program without a console cannot print it.

## Minimum Rust version

Rust 1.88. Install the toolchain and the three targets, then run the test and the three library
builds with `--locked`:

```sh
rustup toolchain install 1.88 --profile minimal
rustup target add --toolchain 1.88 x86_64-unknown-none aarch64-unknown-none-softfloat riscv64imac-unknown-none-elf
cargo +1.88 test --locked
cargo +1.88 build --locked --lib --target x86_64-unknown-none
cargo +1.88 build --locked --lib --target aarch64-unknown-none-softfloat
cargo +1.88 build --locked --lib --target riscv64imac-unknown-none-elf
```

## License

Licensed under either of MIT (LICENSE-MIT) or Apache-2.0 (LICENSE-APACHE), at your option.
