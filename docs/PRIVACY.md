# Privacy

Kerfline has no account, no telemetry, no advertising and no crash reports. It makes no network calls.

## Where your data is

| System | Folder |
| --- | --- |
| Windows | `%LOCALAPPDATA%\app.kerfline.desktop` |
| macOS | `~/Library/Application Support/app.kerfline.desktop` |
| Linux | `~/.local/share/app.kerfline.desktop` |

It holds your jobs, clients' names, prices and stock in a SQLite database, and your settings. The place of the window is kept in the
settings folder of your system under the same name. The data is **not encrypted**: whoever can use your account can read it.

On macOS and Linux, a PDF opened for printing stays in the folder `to-print` until Kerfline starts again.

## What leaves your computer

Only what you send yourself: files you save and share, and pages you print.

The links under **Settings, About** open your browser, and only when you click them. The page for a phone is one file that makes no
network calls.

Kerfline draws its window with the browser part of your system: WebView2 from Microsoft, or WebKit. That part belongs to the system
and follows the system's own privacy settings. The Windows installer downloads WebView2 from Microsoft if it is missing.
