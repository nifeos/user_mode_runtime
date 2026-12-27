/* A user-mode program's layout, shared by every program that links this crate.
 *
 * It lives in the runtime because every program links against it, and one copy is one place to be
 * right about the base. The crate's build script copies it into `OUT_DIR` and puts that directory
 * on the link search path, so a program passes `-C link-arg=-Tlink.ld` and no path.
 *
 * The base is `moho_abi::layout::IMAGE_BASE_VIRTUAL_ADDRESS`: the start of the image band,
 * which runs up to the stack band at 0x7F00_0000, so an image may be 496 MiB. A linker script
 * cannot name a Rust constant, so the number is
 * written here and `user_mode_runtime`'s host test (`src/linker_script.rs`) parses this line and fails if the two
 * differ. Everything above 2 GiB is out of reach for this line: x86_64 links with the small code
 * model, which puts every symbol under 0x8000_0000 (see that crate's docs).
 *
 * The kernel is at 0xffff_..., in TTBR1. A user program is at 0x0000_..., in TTBR0, and the
 * hardware picks between them from bits 63:48 of the address. So a user program can be linked
 * at a low address with no fear of colliding with anything: the kernel is not *in* its address
 * space in any sense it can observe.
 *
 * PHDRS is explicit, and that is the point. Left to itself the linker will happily put .text
 * and .rodata in one PT_LOAD, sharing a page, and a strict loader refuses that (Error::SegmentsOverlap).
 * More importantly, being explicit is what lets us hand the kernel three segments with three
 * different permissions, so that W^X is a property of the file and not just of good manners.
 */

ENTRY(_start)

PHDRS
{
    text   PT_LOAD FLAGS(5);   /* R+X  */
    rodata PT_LOAD FLAGS(4);   /* R    */
    data   PT_LOAD FLAGS(6);   /* R+W  */
    note   PT_NOTE FLAGS(4);   /* R, and inside `rodata`: see the note section below */
}

SECTIONS
{
    . = 0x60000000;

    .text : ALIGN(4096) {
        *(.text._start)         /* the entry point goes first, so `entry` is legible */
        *(.text .text.*)
    } :text

    /* The `rodata` segment starts on a page of its own even when .rodata is empty, which a
     * program that carries a note and has no constants (`least_authority_demo`) is. The linker drops
     * an empty output section and its ALIGN with it, so without this line the note section would follow
     * .text into the same page and the loader would refuse the program with SegmentsOverlap: the
     * .bss rule below, one segment earlier. It happens on all three targets. */
    . = ALIGN(4096);
    .rodata : ALIGN(4096) {
        *(.rodata .rodata.*)
    } :rodata

    /* **The program's manifest, as an ELF note.** `capability_manifest_note::carry!` puts one note
     * in the manifest section this rule names, and this keeps it twice over: in the `rodata`
     * PT_LOAD, so its bytes are in the file and covered by the digest the loading program vouches
     * on, and in a PT_NOTE of its own, which is how a loader finds it (`static_elf`'s `Elf::note`)
     * without section headers, which `strip` may delete from a program that still runs.
     *
     * KEEP, because nothing references the note and the linker would otherwise collect it. It is
     * named before the /DISCARD/ below, and the first rule that matches an input section is the one
     * that places it, so every other `.note*` a toolchain adds is still thrown away. A program that
     * carries no note gets an empty section here and a PT_NOTE with no notes in it, which reads as
     * "no manifest". */
    .note.nife : ALIGN(4) { /* wire literal */
        KEEP(*(.note.nife.*)) /* wire literal */
    } :rodata :note

    /* **LLVM coverage data that is read-only.** `-C instrument-coverage` and clang's
     * `-fprofile-generate` emit the function-name blob in `__llvm_prf_names` and the value-profile
     * names in `__llvm_prf_vns`, both read-only and loadable. They belong in the `rodata` segment
     * beside `.rodata`, not in the writable `data` segment below. The profiling runtime (minicov,
     * or compiler-rt) finds them through the `__start___llvm_prf_names` and
     * `__stop___llvm_prf_names` symbols the linker defines from these output section names, and
     * `llvm-cov` finds the names by the `__llvm_prf_names` section name itself, which is why the
     * section keeps its own name instead of being folded into `.rodata`. */
    __llvm_prf_names : ALIGN(8) {
        *(__llvm_prf_names)
    } :rodata

    __llvm_prf_vns : ALIGN(8) {
        *(__llvm_prf_vns)
    } :rodata

    /* `.data` can be empty while a profile section below is not, and the linker drops an empty
     * output section and its ALIGN with it. Without this line the `data` segment would begin in
     * the last page of `rodata` and the loader would refuse the program with SegmentsOverlap,
     * the `.rodata` rule above again. */
    . = ALIGN(4096);

    .data : ALIGN(4096) {
        *(.data .data.*)

        /* The GOT, placed here on purpose and BEFORE .bss.
         *
         * Left unnamed, the linker appends orphan sections after the last one it was told about,
         * which is .bss. .got has file contents and .bss does not, so the `data` PT_LOAD's
         * p_filesz then stretches past .bss to cover it, p_memsz == p_filesz, and the segment has
         * no zero-fill tail at all. Two things break quietly: the loader has nothing to zero, so
         * .bss is whatever bytes happened to be in the file, and a check that a loaded image's
         * p_memsz exceeds its p_filesz fails.
         *
         * It shows up on x86_64 and not on the other two. This crate delivers this script and the
         * search path `build.rs` adds, not the relocation model: `x86_64-unknown-none` defaults
         * to position-independent code, which links as an `ET_DYN` file with `R_X86_64_RELATIVE`
         * entries in `.rela.dyn`, so a program builds with the static relocation model that
         * README.md gives it in `.cargo/config.toml`. The aarch64 and riscv64 targets are static
         * already. Even with the static relocation model, LLVM's x86-64 backend routes a few
         * references through a GOT entry, where the aarch64 and RISC-V backends produce none for
         * the same source. So this is one line that costs nothing where it is not needed and
         * prevents a silent hole where it is. */
        *(.got .got.plt)
    } :data

    /* **LLVM coverage data that is writable, placed BEFORE .bss.** `-C instrument-coverage` and
     * `-fprofile-generate` emit the per-function counters, records and value-profile data in the
     * `__llvm_prf_*` sections. Left unnamed, each is an orphan the linker appends after the last
     * output section it was told about, which is `.bss`. Every one of them has file contents where
     * `.bss` does not, so the `data` PT_LOAD's p_filesz stretches past `.bss` to cover them,
     * p_memsz == p_filesz, and the segment has no zero-fill tail at all: the GOT failure mode
     * above. The loader then has nothing to zero, so `.bss` keeps whatever bytes happened to be in
     * the file, and a check that a loaded image's p_memsz exceeds its p_filesz fails.
     *
     * Each section stays an output section of its own so the linker defines the
     * `__start___llvm_prf_*` and `__stop___llvm_prf_*` symbols the profiling runtime (minicov, or
     * compiler-rt) reads its section bounds from. Folded into `.data`, the linker would define no
     * such symbols, and the runtime's weak references would resolve to zero and capture nothing.
     * The names are every `__llvm_prf_*` section LLVM's `InstrProfData.inc` lists, less the
     * read-only pair placed in `rodata` above. None is wrapped in `KEEP`: the compiler retains
     * them itself (`SHF_GNU_RETAIN`, or a reference from the instrumented code), while `KEEP`
     * would retain the records of functions `--gc-sections` drops, inflating the profile. */
    __llvm_prf_data : ALIGN(8) {
        *(__llvm_prf_data)
    } :data

    __llvm_prf_cnts : ALIGN(8) {
        *(__llvm_prf_cnts)
    } :data

    __llvm_prf_ucnts : ALIGN(8) {
        *(__llvm_prf_ucnts)
    } :data

    __llvm_prf_bits : ALIGN(8) {
        *(__llvm_prf_bits)
    } :data

    __llvm_prf_vals : ALIGN(8) {
        *(__llvm_prf_vals)
    } :data

    __llvm_prf_vnds : ALIGN(8) {
        *(__llvm_prf_vnds)
    } :data

    __llvm_prf_vtab : ALIGN(8) {
        *(__llvm_prf_vtab)
    } :data

    /* .bss is in the `data` segment but occupies NO space in the file. That is what makes
     * p_memsz > p_filesz, and the loader has to zero the difference.
     *
     * ALIGN(4096) here is not tidiness, it is the same rule the sections above follow, and it was
     * missing. A program with .bss and an EMPTY .data (nothing initialized and non-zero) gets its
     * .data collapsed by the linker, so the `data` PT_LOAD begins at .bss, which without this
     * alignment starts wherever .rodata happened to end. The two segments then share a page and the
     * loader refuses the program with SegmentsOverlap. A program whose buffers are all .bss meets
     * this. */
    .bss : ALIGN(4096) {
        *(.bss .bss.*)
        *(COMMON)
    } :data

    /DISCARD/ : { *(.comment) *(.note*) *(.eh_frame*) }
}
