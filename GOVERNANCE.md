# Governance

LumaCast is maintained by the repository owner and reviewers designated in `.github/CODEOWNERS`.

## Decision making

- Routine bug fixes and small documentation changes are accepted after review.
- Architecture changes, new dependencies, protocol changes, and new platform support require maintainer approval.
- If consensus cannot be reached, the repository owner makes the final decision.

## Review expectations

Reviewers focus on correctness, security, architectural boundaries, test coverage, and documentation. Maintainers should explain rejections and suggest a path forward when possible.

## Becoming a maintainer

Contributors who consistently submit high-quality changes, help review issues and PRs, and demonstrate familiarity with the project's architecture may be invited as maintainers.

## Release process

Releases are created from annotated version tags on `main`. CI validates metadata, builds both editions, verifies updater signatures, and publishes the GitHub Release. The `release` environment should require maintainer approval in repository settings.
