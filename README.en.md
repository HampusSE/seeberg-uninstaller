# Seeberg Uninstaller

[Svenska](README.md) · **English**

Ever uninstalled an app and found a folder with its name still on your PC? Seeberg Uninstaller shows you where matching folders and registry keys are. You choose which ones to move to quarantine.

**[Download for Windows x64 (ZIP)](https://github.com/HampusSE/seeberg-uninstaller/releases/latest/download/Seeberg-Uninstaller-x64.zip)** · [See the walkthrough](docs/screenshots.md) · [Checksums](https://github.com/HampusSE/seeberg-uninstaller/releases/latest/download/SHA256SUMS.txt)

**Four matches for Atlas Studio. Which would you keep?** In this example I’ve left the Roaming folder alone and selected the Local folder and a registry key. The shared folder under Program Files is protected.

<a href="docs/screenshots.md"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/demo.png"><img width="100%" src="docs/demo.webp" alt="Searching for the fictional Atlas Studio, selecting two of four matches and reviewing the paths."></picture></a>

## Uninstall an app

Extract the ZIP and open **Seeberg Uninstaller.exe** as a standard user. The app is portable. The interface is in Swedish. Windows may show an unknown publisher because the executable isn’t signed.

1. Press **Ctrl + F** to search by name, publisher or version. Click a row to [check the command](docs/command.png) before it runs.
2. Save anything you want to keep. Clicking **Avinstallera** launches the app’s own uninstaller or Windows Installer. It may delete user data.
3. Review any leftovers once the uninstall finishes. Nothing is selected by default. Choose the entries you recognize, click **Granska valda** and check the paths before clicking **Flytta till karantän**.

Already removed the app? Choose **Sök rester** and enter its exact name. A matching name can belong to another app. Leave it alone if you’re unsure.

## Restore a folder or registry key

Open **Karantän**, choose an entry and click **Återställ**. Quarantined files still take up disk space. You decide when to delete them permanently.

[![Quarantine can restore an item you moved there. It can’t reinstall the app or recover data deleted by its uninstaller.](docs/quarantine.en.png)](docs/restore.png)

## Windows apps and settings

**Windows-appar** lets you remove selected Windows apps from your own account. This may delete local app data. **Optimering** lets you change three [animation and menu settings](docs/effects.png) individually.

[How scanning works (Swedish)](docs/teknik.md) · [Build with Rust](docs/build.md) · [Report a problem](SECURITY.md) · [MIT license](LICENSE) · [Third-party notices](THIRD-PARTY.txt)
