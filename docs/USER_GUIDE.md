# Revive PC Cleaner user guide

[Back to README](../README.md) · [Security](../SECURITY.md)

## Installation

Use Windows 10 or 11 x64 with WebView2 installed. Download the latest NSIS or MSI installer from the [official releases](https://github.com/im-srr/revive-pc-cleaner/releases/latest). Compare the downloaded file's SHA-256 with the value published for that exact release and asset. Check unexpected security warnings before running anything. Normal launches request UAC elevation as of v0.9.0; quiet logon startup remains non-elevated.

## Everyday maintenance

Start with Smart Care and inspect the results before confirming. Use Deep Cleanup for caches and temporary files, Clutter for storage analysis and duplicates, and Applications for installed programs and leftovers. Do not treat suggested unnecessary processes or old installations as proof that an item is safe to remove. Review each candidate and keep a copy of important data.

Use Startup and Tweaks for specific changes you understand. Some settings affect Windows behavior and background services. Monitor the system from the Performance page or enable the optional taskbar overlay in Settings. Protected System32 processes cannot be stopped through the current process controls.

## Recovery and storage

Eligible file and folder cleanup uses the Purge Bin. Restore items before emptying the bin, or before explicitly removing expired items. Expiration is a manual action in the documented workflow. Registry backups and tweak revert controls are separate from the Purge Bin. Application uninstall, stopping a process and permanent deletion are not ordinary restorable file moves.

| Location | Purpose |
| --- | --- |
| `%LOCALAPPDATA%\Revive PC Cleaner` | Purge Bin and restore staging |
| `%APPDATA%\Revive PC Cleaner` | Settings, activity, registry backups, tweak state and exports |

## Updates and network access

Since v0.9.0, the application checks GitHub for new releases after launch and periodically (documented interval: six hours); it also retrieves release download counts. It may show a notification when an update is available. Open Settings and check for updates to review the signed update and explicitly approve installation. The updater verifies its signature. This does not constitute Authenticode signing.

## Uninstall

Close Revive PC Cleaner completely, including the tray monitor if enabled. Open Windows Settings → Apps → Installed apps, select Revive PC Cleaner and uninstall it. The documented interactive NSIS uninstaller offers the choice to keep application data or permanently remove it. Keeping data is the default; silent and updater uninstalls keep data. MSI uninstall does not offer the same custom prompt.

If you choose to remove remaining data manually, first restore anything you need from the Purge Bin and preserve your backups. Removing the two data directories listed above permanently discards their contents. The app's WebView data may also be stored separately under `com.rasel.revive-pc-cleaner` in local or roaming AppData.

## Troubleshooting

- Close applications that are using files before attempting another cleanup scan.
- Review skipped items and their errors instead of assuming they were removed.
- If installation or an update fails, check the release notes and [open issues](https://github.com/im-srr/revive-pc-cleaner/issues).
- For a suspected vulnerability, follow the private reporting procedure in [SECURITY.md](../SECURITY.md).
