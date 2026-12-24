# Installing Kerfline

Download from the [releases page](https://github.com/fabwaseem/kerfline/releases) and nowhere else.

The files are not signed. A signature costs money each year, and this is a free project. Your system will therefore warn you. Check the
file first, then follow the steps below.

## Check the download

Each release has a `SHA256SUMS.txt`. The line for your file must match what your computer works out:

| System | Command |
| --- | --- |
| Windows (PowerShell) | `Get-FileHash .\Kerfline_0.1.0_x64-setup.exe` |
| macOS | `shasum -a 256 Kerfline_0.1.0_aarch64.dmg` |
| Linux | `sha256sum Kerfline_0.1.0_amd64.AppImage` |

If they differ, delete the file and download it again.

## Windows

1. Open the `.exe`. Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**.
2. It installs for your account only and needs no administrator.

Kerfline draws its window with Microsoft Edge WebView2, which is part of Windows 11 and most copies of Windows 10. If it is missing,
the installer downloads it from Microsoft.

## macOS

1. Open the `.dmg` and drag Kerfline to Applications.
2. Open it. macOS says it cannot check the app. Close that message.
3. Go to **System Settings, Privacy & Security**, scroll down and choose **Open Anyway**.

Kerfline needs macOS 13.3 or newer on Apple silicon. There is no build for Intel Macs yet.

## Linux

- **AppImage:** `chmod +x Kerfline_0.1.0_amd64.AppImage`, then run it.
- **Debian, Ubuntu:** `sudo apt install ./Kerfline_0.1.0_amd64.deb`
- **Fedora, openSUSE:** `sudo dnf install ./Kerfline-0.1.0-1.x86_64.rpm` or `sudo zypper install` with the same file.

It needs WebKitGTK 4.1, which the packages ask for.

## Updating and removing

Kerfline does not look for updates. Install a newer version over the old one; your jobs stay.

Remove it as you remove any program. Your jobs stay in the data folder, listed in [Privacy](PRIVACY.md). Delete that folder too if
you want nothing left.
