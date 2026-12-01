# Contributing

## Prerequisites

The MuxFlow application prerequisites cannot be declared as implemented setup until source manifests and toolchain configuration are present.

When implementation begins, document and verify:

- Required Node.js and Rust versions
- Tauri prerequisites
- MKVToolNix development dependency
- Package installation commands
- Development startup commands
- Test and build commands

## Repository Conventions

- Read `AGENTS.md` before repository work.
- Follow the source-of-truth hierarchy in `AGENTS.md`.
- Use a dedicated branch for every repository-changing task.
- Keep implementation, tests, and documentation changes together.
- Do not commit secrets or sensitive configuration values.
- Preserve unrelated existing changes.
- Review the root README and affected documentation before merging.

## Branch Names

Use lowercase kebab-case names with a category prefix:

```text
feat/<feature-name>
fix/<bug-description>
docs/<documentation-topic>
refactor/<component-name>
perf/<optimization-target>
test/<testing-scope>
chore/<maintenance-task>
security/<security-improvement>
ci/<workflow-improvement>
build/<build-improvement>
hotfix/<urgent-production-issue>
```

## Commit Messages

Use Conventional Commit-style messages:

```text
<type>(<optional-scope>): <imperative-description>
```

Examples:

```text
feat(pairing): add episode-aware subtitle matching
fix(queue): preserve retry state after cancellation
docs(governance): establish project engineering instructions
test(pairing): add ambiguous filename regression coverage
```

## Pull Requests

Every implementation pull request should summarize:

- Purpose and result
- Meaningful changes
- Architecture impact
- Documentation updates
- Actual testing results
- Security and performance implications
- Breaking changes
- Migration and deployment notes
- Merge checklist status

Do not merge while required checks, reviews, or branch protections are unresolved.

## Branch Preservation

Task branches must remain available locally and remotely after merge. Do not delete completed task branches.

## Security

- Never commit credentials or private configuration.
- Validate untrusted file paths and process arguments.
- Do not expose internal stack traces or sensitive logs.
- Report vulnerabilities privately through an established project channel once one exists.

## Maintainer

The sole listed maintainer is ChamathDilshanC:

- GitHub: [@ChamathDilshanC](https://github.com/ChamathDilshanC)
