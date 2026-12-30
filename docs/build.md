# Build Seeberg Uninstaller

[Readme](../README.en.md) · [Svenska](../README.md) · [Screenshots](screenshots.md)

Use a regular PowerShell session on x64 Windows. You need the stable Rust MSVC toolchain (`x86_64-pc-windows-msvc`, Rust 1.90 or later), rustfmt, Clippy, Visual Studio Build Tools with C++ support and the Windows SDK. Run these commands from the repository root.

```powershell
.\scripts\check.ps1
.\scripts\build.ps1
```

The build writes `dist\Seeberg Uninstaller.exe` and prints its SHA-256 hash. Use `-Destination` to choose another folder. The executable links the C runtime statically.

For a quicker check, run `.\scripts\check.ps1 -Quick`. Both modes use the lockfile, check formatting, run Clippy with warnings treated as errors and run tests on one thread.

The full check also opens a hidden Win32 window. Tests read the installed app list, use a small stand-in uninstaller and exercise quarantine with temporary files and an isolated [registry hive](https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-regloadappkeyw). They cover a changed command, cancellation, junctions, conflicts, restore and permanent deletion of test data.

## Package the download

After building the portable app, run `.\scripts\package.ps1`. The script checks the embedded product version and original filename. It writes the following files to an empty `dist\release` folder.

- `Seeberg-Uninstaller-x64.zip` with the portable app, quick start, [MIT license](../LICENSE) and [third-party notices](../THIRD-PARTY.txt)
- `SHA256SUMS.txt` with the hash of each download

Use `-SourceFolder` for a custom build folder and `-Destination` for a fresh output folder. The scripts do not sign or publish the files.

## Before distributing a build

Use a disposable Windows environment with a snapshot. Try a test application that you can reinstall. Check cancellation, permission prompts, a completed uninstall, review, quarantine and restore. Verify a Windows app removal under a test account. Change each visual effect and restore its previous value. The automated checks leave those Windows settings and installed programs alone.

If you submit a change, include a short reproduction and the checks you ran. Replace personal information with sample data in screenshots and logs. See [how to report a security issue](../SECURITY.md).
