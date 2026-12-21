- On Arch and CachyOS, "Restart now" is never offered while a kernel's files are
  missing, and a healthy system is no longer told that an earlier update did not
  finish (packages with no files of their own, such as `base`, looked like a cut).
- Repair puts back a kernel a full disk or a power cut broke: an empty start-up image
  or preset, a kernel whose files went with its record, or a record pacman cannot read
  any more, which left Repair stuck. GRUB's menu is only written once every kernel has
  its start-up image, and the kernel that still works is not touched in the same step.
- After "Keep a second kernel", the kernel you had stays the one GRUB starts first.
  The advice on which kernel to choose names one that starts, never the one running.
  When the disk fills part way through an update, it no longer says nothing was
  changed, and snapper's snapshots are named as what may be holding the room.
  "Update all" waits until the system is repaired. If a full disk cuts short a file
  Crumpet Market is reading, it starts again and says why, instead of vanishing.
