# Security

## Supported versions

Security fixes are considered for the current preview on `main`. Older preview snapshots are unsupported.

## Report a vulnerability

Report suspected vulnerabilities privately through [GitHub security advisories](https://github.com/eddacraft/blodbok/security/advisories/new) for this repository.

Do not open a public issue for a vulnerability, and do not include exploit details in a public discussion.

Include the affected version or commit, the platform, and the smallest reproduction you can share privately. You should receive an acknowledgement after the report is reviewed.

## Scope

blodbok builds static sites from a project tree. Use trusted input only. Neither build sandboxes hostile Markdown, Mermaid or assets. The Rust build renders each diagram in a child process with time and size limits, which contains crashes but is not a security boundary. The Blood build renders diagrams in process without a time limit.

Ordinary builds copy supported files from `docs/`, including media linked only by drafts. Keep private material outside the project.

Governed builds write a private manifest beside the candidate site. The host remains responsible for access checks, cache invalidation and keeping that manifest private.

The optional offline reader is a local rehearsal tool. Copies cannot be recalled. Do not distribute a reader produced from this repository unless a separate release decision says so.
