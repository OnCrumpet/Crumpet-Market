- An update that was cut off (a power cut, a full disk) is noticed on every Debian,
  Ubuntu and Mint, also where sudo is installed, and Repair is offered wherever it
  stands in the way, installing apps included. Repair also mends packages dpkg has to
  install again, which it could not before.
- "Update system" works on Debian and Ubuntu with their unattended-upgrades service
  running: it is waited for only while it is really updating.
- An update that leaves packages half-installed says so ("4 updates were left
  half-installed"), with what stopped it, and never "System updated".
- A software source that cannot be read is named, with a button to switch it off.
