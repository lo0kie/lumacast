# Troubleshooting

This guide covers the most common DLNA, receiver, player, and update problems.

## LumaCast is not visible on my phone

1. Confirm the phone and PC are on the same LAN or hotspot. Guest Wi-Fi and client isolation block discovery.
2. Allow LumaCast on private networks in Windows Firewall. Public-network rules often block SSDP and the HTTP service.
3. Open Settings and check the device port, normally `38080`. Another app may already own the port.
4. Disable VPN/proxy adapters temporarily. LumaCast prefers private LAN interfaces, but virtual adapters can still confuse discovery.
5. Use the restart button on the overview page to re-announce the device without changing settings.

If discovery works but playback fails, select the device again in the phone app and start a fresh cast.

## The player picker does not appear

- The picker opens only when a cast arrives without an active target. If a target is already selected, later casts reuse it.
- The picker is a separate window. Check the taskbar and any "always on top" tools.
- Disable the active player adapter on the Plugins page, or restart LumaCast, to force a new target choice.

## The browser receiver shows a black video or cannot load the stream

- Remote direct sources must allow CORS. Use relay mode for local files and direct remote files when appropriate.
- HLS manifests contain their own segment URLs. Relaying an HLS manifest does not relay its segments, so HLS is intentionally left direct.
- If the browser reports `OpaqueResponseBlocking`, the source is blocked by browser response policy. Try relay mode or another player.
- Confirm `/receiver` is opened from the LAN address shown by LumaCast, not from `localhost` on another device.

## mpv or VLC cannot be controlled

- Full edition: mpv is bundled; no separate installation is needed.
- Lite edition: add a player plugin, enter the executable path, and select the matching built-in protocol such as `mpv (built-in protocol)`.
- VLC requires its HTTP interface configuration to match the adapter settings.
- `launch` transport only starts the player. It cannot pause, seek, change volume, or report progress.

Check the player card on the Plugins page for availability errors.

## Updates fail to install

- The full edition uses `latest.json`; Lite uses `latest-lite.json`. Mixing update endpoints can offer the wrong installer.
- Windows may keep files locked. Close LumaCast and retry if the installer asks.
- Network proxies can block GitHub Releases. Use a local artifact server with `--latest-url-base` only for testing.
- Updater signatures are verified against the configured public key. Do not replace installers or manifests with unsigned copies.

## Plugins are disabled after editing

This is expected. Trust is bound to `plugin.json` and declared entry scripts. If their contents change, the plugin becomes untrusted and disabled. Open the Plugins page and confirm trust again after reviewing the changes.

Only `plugin.json` and declared entry files are covered by the fingerprint. Dependencies loaded by a script are not; review them yourself.

## Logs

Open Settings → Maintenance → Export Logs. Attach the exported file when reporting a bug, but remove private LAN addresses, tokens, and personal media names first.
