- Uninstalling an app that came from apt removes the packages that came with it
  too, so the program is really gone: apt's VLC was one small package that asks for
  a hundred others, and removing it alone left VLC on the machine while its page
  said "Install" again. Packages that were unused before are left alone. After a
  package manager has removed something, it is asked whether it is gone, and the
  page says "is still on this device" where it is not.
- On Linux, the well-known apps on the home page are offered as the system's own
  packages where there is no Flatpak of them to be had, not as Windows programs
  run through Proton: on a Debian without Flatpak, Firefox, VLC and LibreOffice
  come from apt. Debian's Firefox (`firefox-esr`) shares a card with the other
  sources of Firefox and leads it, and in a search a Windows build no longer
  stands above a package made for the system.
