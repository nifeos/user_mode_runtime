# The stranger cadence

The release's whole claim is that a stranger, given this repository and nothing else, can build
the crate and run any proofs it has from the README alone. An agent with no prior knowledge of the project runs that check on a
cadence, and the weekly `stranger cadence` job fails when the
last run is past 28 days.

What a run is:

1. Start from nothing: a fresh agent with no memory, instructions or other context about the project,
   on a clean stock Ubuntu host, cloning the repository from GitHub. It reads only what a stranger
   finds: this repository, the pages it links to, its public issues, crates.io and docs.rs.
2. Follow the README and nothing else: build, test, and run any proofs the crate has.
   The README must name the build and test commands (with any feature a test target needs), the
   bare-metal build with `rustup target add`, the Kani install before the first `cargo kani`, what
   a passing run prints that looks alarming, how to run and revert one falsification patch, and how
   to check the minimum Rust version. A crate with a Kani harness must also name how long the
   proofs take and how to run one harness; for a crate with no harness, such as this one, the
   README must say it has none, and the run checks that `cargo kani` reports no harnesses. Each
   one it lacks is a finding.
3. Note every place the README lied, omitted, or assumed. Those are findings against the README,
   not against the stranger.
4. Commit the agent's report unchanged as `docs/stranger-test-runs/YYYY-MM-DD.md`, record its date
   on the line below, and add a paragraph after that line that begins `Result of that run:`, states
   the outcome in a sentence and links the report. Each finding becomes an issue only when it
   gives a wrong result, is a security matter or blocks other work, and otherwise goes on the
   repository's cleanup issue, the one open issue titled `Cleanup: small findings` (open it if
   there is none). Report a vulnerability privately, as `SECURITY.md` says, never in a public
   issue; when the report describes one, record the date now, and commit and link the report only
   after the release that fixes it. Link each public issue from that paragraph. The report sits in
   its own folder because the prose gates read `docs/*.md` only, and the standalone vocabulary and
   spelling checks skip `docs/stranger-test-runs/`; a report kept unchanged is not written to pass
   them.

Last run: 2026-12-22

Result of that run: the stranger built the crate and an example program on all three targets, passed the host tests, the three bare-metal builds, the falsification patch and the minimum Rust version check once it had installed the tools the README does not name, and reported 20 findings: 17 in the documents, one in the code and two in both. The report is [docs/stranger-test-runs/2026-12-22.md](stranger-test-runs/2026-12-22.md). Its findings live in [#10](https://github.com/nifeos/user_mode_runtime/issues/10), [#12](https://github.com/nifeos/user_mode_runtime/issues/12), [#13](https://github.com/nifeos/user_mode_runtime/issues/13), [#14](https://github.com/nifeos/user_mode_runtime/issues/14), [#15](https://github.com/nifeos/user_mode_runtime/issues/15), [#16](https://github.com/nifeos/user_mode_runtime/issues/16) and [#17](https://github.com/nifeos/user_mode_runtime/issues/17), and as these cleanup comments on [#11](https://github.com/nifeos/user_mode_runtime/issues/11): [#11 comment](https://github.com/nifeos/user_mode_runtime/issues/11#issuecomment-7967983563), [#11 comment](https://github.com/nifeos/user_mode_runtime/issues/11#issuecomment-7967984226), [#11 comment](https://github.com/nifeos/user_mode_runtime/issues/11#issuecomment-7968127222), [#11 comment](https://github.com/nifeos/user_mode_runtime/issues/11#issuecomment-7968128542), [#11 comment](https://github.com/nifeos/user_mode_runtime/issues/11#issuecomment-7968132368), [#11 comment](https://github.com/nifeos/user_mode_runtime/issues/11#issuecomment-7968133582), [#11 comment](https://github.com/nifeos/user_mode_runtime/issues/11#issuecomment-7968134702), [#11 comment](https://github.com/nifeos/user_mode_runtime/issues/11#issuecomment-7968136141), [#11 comment](https://github.com/nifeos/user_mode_runtime/issues/11#issuecomment-7968137161), [#11 comment](https://github.com/nifeos/user_mode_runtime/issues/11#issuecomment-7968138438), [#11 comment](https://github.com/nifeos/user_mode_runtime/issues/11#issuecomment-7968140069), [#11 comment](https://github.com/nifeos/user_mode_runtime/issues/11#issuecomment-7968141255) and [#11 comment](https://github.com/nifeos/user_mode_runtime/issues/11#issuecomment-7968142270).
