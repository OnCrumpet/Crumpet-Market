- An update that was cut off (a power cut, a full disk) is noticed on every Debian,
  Ubuntu and Mint, also where sudo is installed, and Repair is offered wherever it
  stands in the way, installing apps included. Repair also mends a power cut while a
  kernel or a library was being unpacked: it takes one password, carries on through
  every step when one fails, and goes round again until dpkg and apt both find the
  system sound.
- "Update system" works on Debian and Ubuntu with their unattended-upgrades service
  running: it is waited for only while it is really updating.
- An update that leaves packages half-installed says so ("4 updates were left
  half-installed"), with what stopped it, and never "System updated".
- A software source that cannot be read is named by its address and the file it is
  in, with a button that switches off that one entry and nothing else.
- An update stopped by a file two packages both have says which file and which
  package.
- On Mint, where a source's list was never fetched, the system is no longer said to
  be up to date.
- An update started outside a desktop session goes ahead even where the system
  refuses to hold off sleep and shutdown for it, and its log says so.
- The sidebar no longer shows the last run's final line when the next one starts.
- On Linux Mint, packages its Update Manager is told to ignore are held back and left
  out of a system update, as Mint's own updater does.
