// What Crumpet Market's sign-in page does, all of it. Kept short so that it can be read.
//
// The address this page was opened with ends in "#to=…&k=…&s=…&l=…", put there by
// the Crumpet Market on the TV and shown as a QR code. A browser keeps what comes after "#"
// to itself: it is not sent to this page's server or to anyone. "k" is a key only
// that TV has; "to" is the TV's own address on the home network.
//
// Or it was opened with nothing after "#", and the person types the code the TV shows
// beside the picture: sixteen letters that hold the TV's address and a shorter secret,
// from which the key is worked out here and on the TV alike (see `askedFor`).
//
// A key of the person's own and the password of their media server stay good for long, and
// a phone keeps the addresses it went to. For those the address has "p=" in place of "k=":
// a public key of the TV's, which opens nothing. The page seals to it with a pair of keys
// of its own (see `sealTo`), and nothing in the phone's history opens what was sent.
//
// The page takes the one-time code a store's sign-in ends with, seals it with the
// key (AES-256-GCM, done by the browser itself), and sends the browser on to the TV
// with the sealed code. Nothing is sent anywhere else, nothing is kept but what the page
// was opened with (in its own tab, so that it can be opened anew), and without the key
// the sealed code is of no use to anyone who sees it go by.

'use strict';

// Bytes as letters a web address can carry ("base64url", without padding), and back.
function toLetters(bytes) {
  let text = '';
  for (const byte of bytes) text += String.fromCharCode(byte);
  return btoa(text).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function fromLetters(text) {
  if (!/^[A-Za-z0-9_-]*$/.test(text)) return null;
  try {
    const plain = atob(text.replace(/-/g, '+').replace(/_/g, '/'));
    return Uint8Array.from(plain, (letter) => letter.charCodeAt(0));
  } catch {
    return null;
  }
}

// Bytes one after the other.
function together(...parts) {
  const all = new Uint8Array(parts.reduce((length, part) => length + part.length, 0));
  let at = 0;
  for (const part of parts) {
    all.set(part, at);
    at += part.length;
  }
  return all;
}

// Is this an address on a home network, as the TV writes its own? Only such an
// address is ever sent on to: this page is not a way to send a browser anywhere else.
function onHomeNetwork(host) {
  // Four plain numbers, none written with a zero in front: a browser reads "010" as
  // eight (it takes a leading zero for octal), so "010.1.2.3" would look like a
  // home address here and be a public one to the browser.
  const part = '(0|[1-9]\\d{0,2})';
  const four = new RegExp(`^${part}\\.${part}\\.${part}\\.${part}$`).exec(host);
  if (four) {
    const [a, b] = [Number(four[1]), Number(four[2])];
    if (four.slice(1).some((number) => Number(number) > 255)) return false;
    // The ranges kept for networks at home. (Not the range carriers share among
    // customers: an address there is somebody else's network. And not the one a
    // device gives itself when nothing hands it an address: a TV with only that is
    // not on a network a phone can reach it over, and elsewhere that range holds
    // things a sign-in must never be sent to.)
    return a === 10 || (a === 172 && b >= 16 && b <= 31) || (a === 192 && b === 168);
  }
  // The newer kind of address, in brackets: only the range kept for home networks.
  return /^\[f[cd][0-9a-f]{2}:[0-9a-f:]+\]$/.test(host);
}

// What came after "#", checked: where to send, the key, which sign-in, which language.
function asked(hash) {
  const said = new URLSearchParams(hash.replace(/^#/, ''));
  const to = said.get('to') || '';
  const parts = /^(.+):([1-9]\d{1,4})\/([0-9a-f]{32})$/.exec(to);
  if (!parts || !onHomeNetwork(parts[1]) || Number(parts[2]) > 65535) return null;
  // And the browser must read that address exactly as it was just read here: where
  // it would be sent is asked of the browser itself, and must be the same place.
  try {
    const where = new URL(onward(to, ''));
    if (where.protocol !== 'http:' || where.hostname !== parts[1] || (where.port || '80') !== String(Number(parts[2]))) return null;
    if (where.username || where.password || where.pathname !== `/${parts[3]}`) return null;
  } catch {
    return null;
  }
  const what = said.get('s');
  if (!Object.hasOwn(STORES, what)) return null;
  const language = (said.get('l') || 'en').slice(0, 2);
  // Each kind in its own way only: what stays good for long is never sealed with a key
  // that the address holds.
  if (said.has(STORES[what].lasts ? 'k' : 'p')) return null;
  if (STORES[what].lasts) {
    // A 4 and the two halves of the point. (That it is on the curve the browser checks.)
    const point = fromLetters(said.get('p') || '');
    return point && point.length === 65 && point[0] === 4 ? { to, point, what, language } : null;
  }
  const key = fromLetters(said.get('k') || '');
  return key && key.length === 32 ? { to, key, what, language } : null;
}

// The letters a typed code is made of (no I, L, O or U), and which sign-in and which kind
// of home address its first ones say: Crumpet Fetch's `phone.rs` has the whole layout.
const TYPED = '0123456789ABCDEFGHJKMNPQRSTVWXYZ';
const SIGN_INS = ['gog', 'epic', 'amazon', 'steam', 'streaming', 'server'];

const hex = (bytes) => Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
const sha256 = async (bytes) => new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));

function tenBytes(value) {
  return Uint8Array.from({ length: 10 }, (_, at) => Number((value >> BigInt(72 - 8 * at)) & 255n));
}

// What a typed code stands for, as `asked` gives it, or null for what is no code. Only a
// home network's address can be said in one, or one of Steam's own.
async function askedFor(text) {
  const letters = text.toUpperCase().replace(/[\s\u2010-\u2015-]/g, '').replace(/[IL]/g, '1').replace(/O/g, '0');
  if (letters.length !== 16) return null;
  let value = 0n;
  for (const letter of letters) {
    const at = TYPED.indexOf(letter);
    if (at < 0) return null;
    value = (value << 5n) | BigInt(at);
  }
  // Its last letter is a check on the others.
  const check = (await sha256(tenBytes(value & ~31n)))[0] >> 3;
  if (BigInt(check) !== (value & 31n)) return null;
  const what = SIGN_INS[Number(value >> 77n)];
  // Steam's holds the number in the address of Steam's own code: nobody is asked in between.
  if (what === 'steam') {
    if ((value >> 5n) & 15n) return null;
    return { to: `https://s.team/q/${(value >> 73n) & 15n}/${(value >> 9n) & 0xffffffffffffffffn}`, what };
  }
  const size = [16n, 20n, 24n][Number((value >> 75n) & 3n)];
  const first = [0xc0a80000n, 0xac100000n, 0x0a000000n][Number((value >> 75n) & 3n)];
  if (!what || !size) return null;
  const host = Number(first | ((value >> (65n - size)) & ((1n << size) - 1n)));
  const port = 49152 + Number((value >> 65n) & 1023n);
  const typed = await crypto.subtle.importKey('raw', tenBytes(value), 'PBKDF2', false, ['deriveBits']);
  const how = { name: 'PBKDF2', hash: 'SHA-256', salt: new TextEncoder().encode('crumpet-market typed sign-in'), iterations: 210000 };
  const key = new Uint8Array(await crypto.subtle.deriveBits(how, typed, 256));
  const place = hex((await named('crumpet place\n', key)).slice(0, 16));
  const to = `${[24, 16, 8, 0].map((shift) => (host >>> shift) & 255).join('.')}:${port}/${place}`;
  if (!onHomeNetwork(to.split(':')[0])) return null;
  return { to, key, what, language: '' };
}

// The SHA-256 of a name and the key: something worked out from the key for one use.
async function named(name, key) {
  return sha256(together(new TextEncoder().encode(name), key));
}

// What each store is called, and what the address its sign-in ends at has in it. `lasts`:
// what is sent stays good for long after, and is sealed to a public key when scanned.
const STORES = {
  gog: { name: 'GOG', has: 'code=' },
  epic: { name: 'Epic', has: 'authorizationCode' },
  amazon: { name: 'Amazon', has: 'authorization_code=' },
  // No store: a key of the person's own for where movies and shows can be watched, and
  // where their own media server is.
  streaming: { name: 'Movie of the Night', has: '', lasts: true },
  server: { name: '', has: '', lasts: true },
};

// What Amazon is told of the TV, and what its one-time code is good with: both worked out
// from the key, so that the TV has them too. Amazon is told only the second's SHA-256.
async function forAmazon(key) {
  const serial = hex((await named('crumpet amazon serial\n', key)).slice(0, 16)).toUpperCase();
  const verifier = hex(await named('crumpet amazon verifier\n', key));
  return { serial, verifier };
}

// The store's own sign-in page, or where a key is had (a server at home is nowhere to be
// opened: it is only told of). The same three addresses Crumpet Market opens in its own
// window on a computer, each in the name of that store's own app.
async function opens(want) {
  if (want.what === 'gog') {
    return 'https://auth.gog.com/auth?client_id=46899977096215655&redirect_uri=https%3A%2F%2Fembed.gog.com%2Fon_login_success%3Forigin%3Dclient&response_type=code&layout=client2';
  }
  if (want.what === 'epic') {
    return 'https://www.epicgames.com/id/login?redirectUrl=https%3A//www.epicgames.com/id/api/redirect%3FclientId%3D34a02cf8f4414e29b15921876da36f9a%26responseType%3Dcode';
  }
  if (want.what === 'streaming') return 'https://developers.movieofthenight.com/';
  if (want.what === 'server') return '';
  const { serial, verifier } = await forAmazon(want.key);
  const text = new TextEncoder();
  const id = 'http%3A%2F%2Fspecs.openid.net%2Fauth%2F2.0';
  return (
    `https://www.amazon.com/ap/signin?openid.ns=${id}` +
    `&openid.claimed_id=${id}%2Fidentifier_select&openid.identity=${id}%2Fidentifier_select` +
    '&openid.mode=checkid_setup&openid.oa2.scope=device_auth_access' +
    '&openid.ns.oa2=http%3A%2F%2Fwww.amazon.com%2Fap%2Fext%2Foauth%2F2' +
    '&openid.oa2.response_type=code&openid.oa2.code_challenge_method=S256' +
    `&openid.oa2.client_id=device%3A${hex(text.encode(`${serial}#A2UMVHOX7UP4V7`))}&language=en_US&marketPlaceId=ATVPDKIKX0DER` +
    '&openid.return_to=https%3A%2F%2Fwww.amazon.com&openid.pape.max_auth_age=0' +
    '&openid.assoc_handle=amzn_sonic_games_launcher&pageId=amzn_sonic_games_launcher' +
    `&openid.oa2.code_challenge=${toLetters(await sha256(text.encode(verifier)))}`
  );
}

// The one-time code in what the person pasted: the address the store's sign-in ended at
// (for Epic, the text it shows), or the code by itself.
function codeIn(pasted, what) {
  const text = pasted.trim();
  if (what === 'epic') {
    const said = /"authorizationCode"\s*:\s*"([0-9a-fA-F]{32})"/.exec(text);
    if (said) return said[1];
    return /^[0-9a-fA-F]{32}$/.test(text) ? text : null;
  }
  if (what === 'amazon') {
    const inAddress = /[?&]openid\.oa2\.authorization_code=([A-Za-z0-9][A-Za-z0-9._-]{7,399})(?:[&#]|$)/.exec(text);
    if (inAddress) return inAddress[1];
    return /^[A-Za-z0-9][A-Za-z0-9._-]{7,399}$/.test(text) && !/amazon/i.test(text) ? text : null;
  }
  if (what === 'streaming') return /^[A-Za-z0-9_.=+/-]{16,512}$/.test(text) ? text : null;
  const inAddress = /[?&]code=([A-Za-z0-9_-]{8,400})(?:[&#]|$)/.exec(text);
  if (inAddress) return inAddress[1];
  return /^[A-Za-z0-9_-]{8,400}$/.test(text) ? text : null;
}

// What is told of a media server: its address, and who the person is there, where they gave
// that too. Null without an address.
function serverIn(address, name, password) {
  const said = { address: address.trim(), name: name.trim(), password };
  const sane = Object.values(said).every((text) => new TextEncoder().encode(text).length <= 300);
  return said.address && sane ? JSON.stringify(said) : null;
}

// Seal words with the TV's key. What comes back is 12 random bytes (never used
// twice with one key) and then the sealed words, as letters.
async function seal(keyBytes, words, nonce) {
  const key = await crypto.subtle.importKey('raw', keyBytes, 'AES-GCM', false, ['encrypt']);
  const iv = nonce || crypto.getRandomValues(new Uint8Array(12));
  const sealed = new Uint8Array(await crypto.subtle.encrypt({ name: 'AES-GCM', iv }, key, new TextEncoder().encode(words)));
  return toLetters(together(iv, sealed));
}

// Seal words to a TV's public key, so that nothing in an address opens them: not the TV's
// with that key in it, nor the one the browser goes on to. A pair of keys is made for this
// one time; from its private one and the TV's public one comes the key that seals, and the
// TV works out the same from the other two. What comes back is this pair's public key and
// then what `seal` makes. Which kind it is and both public keys are worked into the key.
// Fails where `point` is no point of the curve. (Crumpet Fetch's `sealed.rs` is the other side.)
async function sealTo(point, what, words, pair, nonce) {
  const curve = { name: 'ECDH', namedCurve: 'P-256' };
  const theirs = await crypto.subtle.importKey('raw', point, curve, false, []);
  const ours = pair || (await crypto.subtle.generateKey(curve, false, ['deriveBits']));
  const own = new Uint8Array(await crypto.subtle.exportKey('raw', ours.publicKey));
  const shared = await crypto.subtle.deriveBits({ name: 'ECDH', public: theirs }, ours.privateKey, 256);
  const text = new TextEncoder();
  const how = { name: 'HKDF', hash: 'SHA-256', salt: text.encode('crumpet-market sealed to a TV, 1'), info: together(text.encode(`${what}\n`), point, own) };
  const from = await crypto.subtle.importKey('raw', shared, 'HKDF', false, ['deriveBits']);
  const key = new Uint8Array(await crypto.subtle.deriveBits(how, from, 256));
  return toLetters(together(own, fromLetters(await seal(key, words, nonce))));
}

// Seal words for what was asked: to the TV's public key where the address had one, else with
// the key that was in it or that the typed letters stand for.
const sealFor = (want, words) => (want.point ? sealTo(want.point, want.what, words) : seal(want.key, words));

// Where the browser is sent with the sealed code: the TV, and nowhere else.
function onward(to, sealed) {
  return `http://${to}?d=${sealed}`;
}

if (typeof module !== 'undefined') module.exports = { toLetters, fromLetters, onHomeNetwork, asked, askedFor, forAmazon, opens, codeIn, serverIn, seal, sealTo, sealFor, onward };
