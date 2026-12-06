# FAQ

## What is LumaCast?

A lightweight desktop DLNA/UPnP Media Renderer. Your phone discovers it on the LAN and casts media to your PC. You choose whether the browser receiver or a local player handles playback.

## What is the difference between the full and Lite editions?

The full edition bundles mpv. The Lite edition does not include mpv; users can install it themselves or connect VLC, PotPlayer, MPC-HC/BE, or any executable through player plugins. The browser receiver is available in both editions.

## Does LumaCast play media itself?

No. It receives the cast and controls the selected player. The browser receiver uses the browser's HTML5 video pipeline.

## Why does the player picker appear?

A cast needs a target. The first cast, or any cast with no active target, opens the picker. Later videos for the same target reuse the selected player.

## Can I cast to multiple players at once?

No. LumaCast maintains one active session and one target.

## Are plugins safe?

Plugins are separate processes running with your user permissions. LumaCast does not sandbox them. Only enable plugins you trust. Trust is disabled automatically when `plugin.json` or declared entry scripts change.

## Why are position updates not plugin events?

Position changes are reported frequently. LumaCast does not emit an event for every position update to avoid high-frequency plugin execution.

## Can I use HLS through the local relay?

No. HLS manifests reference their own segment URLs. Relaying the manifest alone would leave segments pointing at the original source. HLS is passed directly to the receiver or player.

## Which platforms are supported?

Windows 11 x64 is currently the release target. macOS and Linux code paths are partially reserved, but internal-player support is not enabled or verified there.

## Why is the UI Chinese only?

The current resource bundle is `zh-CN`. The i18n layer and typed keys are ready for more languages; contributions are welcome.

## How do I report a security issue?

See `SECURITY.md`. Do not open a public issue for a vulnerability.
