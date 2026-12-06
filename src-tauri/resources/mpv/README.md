# Bundled mpv

LumaCast ships mpv as a separate executable for the built-in player.

- Version: mpv v0.42.0-248-g97f1d5071
- Build: shinchiro/mpv-winbuild-cmake, 2026-12-04, x86_64
- Source: https://github.com/mpv-player/mpv
- Build source: https://github.com/shinchiro/mpv-winbuild-cmake

`mpv.exe` is not stored in Git. `scripts/fetch_mpv.py` downloads the pinned
archive and verifies both the archive and executable SHA256 before installing
it here.

mpv is licensed under GPLv2-or-later with LGPL parts. See `Copyright`,
`LICENSE.GPL`, and `LICENSE.LGPL` in this directory. LumaCast launches it as a
separate process; the application source remains under the MIT license.
