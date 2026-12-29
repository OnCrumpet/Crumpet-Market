# What Crumpet Market keeps on the web

Crumpet Market needs no server of its own to work. This folder is the one thing it keeps on
the web: plain files, published as they are by `.github/workflows/pages.yml` to
<https://oncrumpet.github.io/Crumpet-Market/>.

- `signin/`: the page a phone opens, from a code on a TV's screen, to sign in to a store
  (GOG, Epic or Amazon) for that TV. It also takes the person's own key for streaming
  services, and the address, name and password (or, of a music server, an API key) of their own media server. It
  is static, receives nothing, and stores nothing: what the TV needs comes after the `#` of the page's address, which a browser sends to
  no server. Opened without it, the page asks for the sixteen letters the TV shows
  beside the picture, and works the same things out from them in the browser. (For Steam
  the letters are the address of Steam's own code, and the page goes there.) `seal.js`
  is all it does and is short enough to read; `sealed.rs` in Crumpet Fetch's accounts
  crate (`crates/accounts/src/sealed.rs` there) says why it is safe and what that rests
  on. `crates/accounts/src/phone.rs` there makes and reads the letters. `check.mjs` is
  its test, which CI runs with Node, against `vector.json` and `typed.json`.
