# Bilby for Scoop

Install [Bilby](https://github.com/AndrewGBest/Bilby), an app store that only shows
what runs on your device, with [Scoop](https://scoop.sh):

```powershell
scoop bucket add bilby https://github.com/AndrewGBest/bilby-scoop
scoop install bilby/bilby
```

Scoop then keeps it up to date (`scoop update bilby`). This bucket follows Bilby's
releases by itself: its Excavator workflow looks for a new release every few hours
and updates `bucket/bilby.json`, checksum and all.
