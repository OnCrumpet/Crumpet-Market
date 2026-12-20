- On postmarketOS and Alpine, the system's own packages (apk) are offered beside
  Flathub, installed and removed with the system's password prompt, and the system's
  updates are checked and installed through apk. Where apk has not fetched its lists
  yet, the system says so, and Check again fetches them.
- A Linux whose package manager Crumpet Market does not know no longer says "Up to
  date" in green: it points to that system's own updater.
- The AppImage started on a musl system (Alpine, postmarketOS) now says which file
  to use instead of failing with "not found".
