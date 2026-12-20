- On Fedora Kinoite, Silverblue and Bazzite, the room check before an update
  measures the disk the new image is written to, not the read-only image itself, so
  Update system is no longer refused there for want of room.
- A system that follows a container image (Bazzite, Bluefin) finds a newer image by
  its published digest where rpm-ostree's own check says there is none.
- On Fedora, a cut-off update that left packages recorded twice is noticed, and
  Repair removes the old copies.
- On Fedora, a newer kernel installed beside the running one asks for a restart.
- On a system that is one image, Settings › Updates offers to go back to the image
  before this one (asked first; it starts from the next restart).
- On a system that is one image (Bazzite), Uninstall is offered only for packages
  layered onto it, not for those that are part of the image.
- Settings no longer names Firefox as the system's browser where the system's list
  names it but it is not installed (Bazzite).
- A game controller's D-pad and stick move between controls in the desk and phone
  layouts too (as Tab does), not only on the TV.
- An older system image waiting for the restart (gone back to, or put there by hand)
  is said as "Restart to go back", not as updates installed.
- Bazzite's version no longer carries the name of the Fedora desktop it is built on.
