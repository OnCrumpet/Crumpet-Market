- On a fresh Fedora, the apps of its own repositories are found: dnf is asked as you,
  and keeps its lists in your own cache, where they were looked for only in the
  system's (empty until dnf has run, and root's alone after).
- On a Fedora that ships Flathub turned off, Flathub's apps are not offered as if
  they could be installed, and Settings › Sources has "Turn on Flathub for more
  apps." with a button. On desktop, phone and TV.
- Uninstalling a package on Fedora uses dnf, which takes away with it what nothing
  else needs once it is gone; it is first asked what would go, and nothing that
  other software needs is taken.
