- On Arch and CachyOS, installing something that needs a graphics driver (Steam asks
  for a Vulkan driver) brings the one that fits the computer's graphics, by the rules
  CachyOS's chwd follows, instead of whichever pacman lists first. That was mesa-git
  on CachyOS, which stopped Steam installing, and NVIDIA's driver on a computer
  without an NVIDIA card.
