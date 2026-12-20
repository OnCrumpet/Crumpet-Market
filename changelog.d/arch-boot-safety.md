- On CachyOS and Arch, Crumpet Market no longer says the kernel's files are missing
  when it only cannot look inside /boot (CachyOS keeps it for the administrator), and
  it knows where Limine, GRUB, systemd-boot and unified images keep their kernels. The
  update and Repair check them themselves, as the administrator.
- A system update installs each kernel by itself, after everything else, and checks
  it before the next: a power cut or a full disk can no longer take away every kernel
  at once. The page names the second kernel to choose in the start menu if the
  computer doesn't start, and "Keep a second kernel" puts it in GRUB's menu.
- Repair does nothing on a nearly full disk and says so, rebuilds start-up images with
  the system's own tool (Limine's on CachyOS), leaves a healthy kernel alone, mends
  package records a cut emptied, and no longer reports success after pacman failed.
- Removing a second kernel takes its headers and modules with it.
- The Library says "Your apps are up to date" where the system has updates of its own.
