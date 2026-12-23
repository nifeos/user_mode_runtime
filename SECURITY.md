# Security policy

A security report here is about shipped code: a way to make the crate corrupt memory it confines,
spend unbounded resources, or verify a property that does not hold. Report through GitHub's
private vulnerability reporting, which this repository has enabled. What you get back is a real
person reading the report, not a triage queue.

Two facts about how this code is written are worth knowing before you read it. Most of it was
written by AI agents working in parallel, with one human reviewing the design and the
outcomes. The crate has no Kani harnesses; the README's
[What is proven](README.md#what-is-proven) section names what checks it. Where a property the
crate claims is carried by a proof harness in the tree, the harness carries a falsification patch
that shows what turns it red, or a stated reason it cannot; a report that contradicts a harness is
also a bug in the harness, and both halves are interesting.

## Supported versions

Before the first release, the crate sets `publish = false` and carries no tag, and the supported
revision is the newest commit on `main`. A fix lands there, and a security report should name the
commit it was found at. After the first release, the newest release is supported, and a fix lands as
a new version you can take. Dependabot proposes the crate's dependencies weekly, 7 days after each
release and a security fix at once.
