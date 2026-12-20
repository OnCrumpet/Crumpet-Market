- A system update that stops says why in plain words, where it was "stopped with an
  error (code 1)": a full disk as pacman and dnf report it, the network as dnf and
  pacman report it, two packages in conflict (nothing changed), or else the tool's
  own last error line.
- Opened while another updater is at work (begun earlier, or the system's own),
  Crumpet Market says the system is being updated instead of "Checking for updates…"
  until it ends; and the files a system update writes stay readable, so the next
  check no longer fails where the system's umask is strict.
