A desktop library for 3D assets: find, preview, organize and import into A Real Engine, Blender, Unity and Unreal.

## New in 0.1.3

- Windows: an update could leave the old program in place and still report success, if something blocked the program file for a moment. The installer waits for it now, and says so if it cannot replace it.

New in 0.1.2: forgetting missing assets and removing a folder or library takes seconds in large libraries, and the app shows that it is working on it.

To update, install it over the version you have. Your libraries stay as they are. Versions before 0.1.2 cannot open them any more after that.

## Which file

| System | File |
| --- | --- |
| Windows 10 and 11 | `windows-setup.exe` installs it for you, without administrator rights |
| Ubuntu 22.04, Debian 12 and newer | `linux-amd64.deb` |
| Other Linux systems | `linux-x86_64.AppImage`: allow it to run, then start it |

- The installer is not signed yet, so Windows may warn about an unknown publisher. The `.sha256` files are there to compare the download.
- Your files stay where they are and are never changed.
- Linux is new. Programs are found if they can be started by name, or are chosen in the settings.
