# Security Policy

## Supported versions

| Version | Supported |
| ------- | --------- |
| 0.1.x   | Yes       |

Only the latest released patch version receives security fixes.

## Reporting a vulnerability

Please do **not** report security issues in public GitHub issues or discussions.

Use GitHub's private vulnerability reporting feature for this repository ("Security" → "Report a vulnerability"). If that is unavailable, contact the maintainers through the repository owner's public profile and request a private channel.

Include:

- Affected version and edition (full or Lite)
- Attack prerequisites, such as LAN access or a local account
- Steps to reproduce or a proof of concept
- Expected impact
- Any suggested mitigation

You should receive an acknowledgement within 7 days. A fix or mitigation plan will be communicated before public disclosure whenever possible. Please give maintainers a reasonable window to address the issue before publishing details.

## Security model

LumaCast runs a DLNA/UPnP renderer on the local network and can execute user-installed plugins as separate processes.

- Plugins are **not sandboxed**. They run with the current user's permissions. Only enable plugins you trust.
- Plugin trust is bound to `plugin.json` and declared entry scripts. Changes revoke trust and disable the plugin.
- The media relay validates schemes, addresses and redirect targets to reduce SSRF risk, but it intentionally permits ordinary LAN sources.
- The browser receiver and updater manifests should only be opened from trusted local or project-controlled URLs.
- Signing keys and updater private keys must never be committed.

## Out of scope

- Vulnerabilities that require the user to deliberately install and run a malicious plugin.
- Malicious media content crafted to exploit vulnerabilities in the user's own external player.
- Unsupported development builds or modified binaries.

Reports that are out of scope may still be useful; they will be handled as regular bugs when appropriate.
