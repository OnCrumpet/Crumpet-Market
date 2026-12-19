- A `.deb`, `.rpm` or pacman package from a maker's website or a release is installed
  by the system's own package manager, through the password prompt (on a TV, the one
  on screen), instead of being handed to a desktop that may have nothing to open it
  with. It is said to be installed only once the package manager lists it. It opens
  from its menu entry and is uninstalled by the package manager; on apt its system
  settings go with it, which Uninstall says beforehand.
- Before the password is asked for, the package is checked: one made for another
  processor, one whose install would take other software away, and on openSUSE one
  whose signature can't be checked are not installed, each with one line that says so.
- A maker's package that sets up the maker's own software source (Chrome's adds
  Google's) asks first, and its Safety card says it updates with the system from
  there. One that would set up a source its page didn't name is not installed, and a
  source left behind after uninstalling is said.
- On Linux without Flathub, Google Chrome is Google's own package, not the Windows
  build. On Debian and Ubuntu it is checked against the checksum in Google's own
  package index.
