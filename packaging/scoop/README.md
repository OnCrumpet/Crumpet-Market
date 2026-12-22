# Crumpet Market for Scoop

Install [Crumpet Market](https://github.com/OnCrumpet/Crumpet-Market), an app store that
only shows what runs on your device, with [Scoop](https://scoop.sh):

```powershell
scoop bucket add crumpet https://github.com/OnCrumpet/Crumpet-Scoop
scoop install crumpet/crumpet-market
```

`scoop update crumpet-market` brings a newer version. This bucket follows Crumpet Market's
releases by itself: its Excavator workflow looks for a new one every few hours and
updates `bucket/crumpet-market.json`, checksum and all.
