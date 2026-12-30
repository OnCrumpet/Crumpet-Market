// A check of seal.js that anyone can run: `node site/signin/check.mjs`. It holds the
// addresses the page must take and the ones it must refuse (among them the ways a
// public address can be dressed up as a home one), and that sealing has not changed.
import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
const s = createRequire(import.meta.url)('./seal.js');

const key = 'q6urq6urq6urq6urq6urq6urq6urq6urq6urq6urq6s';
const secret = '0f'.repeat(16);
const taken = (to) => !!s.asked(`#to=${to}&k=${key}&s=gog`);
const home = ['192.168.1.20:41234', '10.0.0.5:80', '172.20.3.4:8080', '[fd12:3456::1]:5000'];
const not = [
  // A browser reads a number with a zero in front as octal: these are public addresses.
  '010.1.2.3:80', '172.016.0.1:80', '100.064.0.1:80', '192.168.01.1:80', '0x0a.0.0.1:80',
  // Someone else's network, a name that only begins like an address, a name before an @.
  // What a device gives itself with no network, where other things live too.
  '169.254.1.2:5000', '169.254.169.254:80', '[fe80::1]:5000',
  '100.100.1.1:80', '8.8.8.8:80', '127.0.0.1:80', '[2001:db8::1]:80', '192.168.1.1.evil.com:80', 'user@192.168.1.1:80',
  '10.0.0.1%2e:80', '10.0.0.1 :80', '192.168.1.1:080', '192.168.1.1:99999',
  // An address written as one number, or with parts left out, or a dot after it.
  '3232235777:80', '0xC0A80101:80', '10.1:80', '192.168.1:80', '10.0.0.1.:80',
  // Digits and dots that only look like them.
  '\uff11\uff10.0.0.1:80', '10\u30020\u30020\u30021:80',
  // The newer kind of address carrying an older one, a zone, a range no longer kept, capitals.
  '[::ffff:8.8.8.8]:80', '[fd00::8.8.8.8]:80', '[fe80::1%25eth0]:80', '[fec0::1]:80', '[FD00::1]:80',
  // What a browser would drop or read as something else.
  '10.0.0.1\t:80', '10.0.0.1\\@evil.com:80', 'evil.com#10.0.0.1:80',
];
let wrong = 0;
for (const to of home) if (!taken(`${to}/${secret}`)) wrong += console.log('wrongly refused:', to) || 1;
for (const to of not) if (taken(`${to}/${secret}`)) wrong += console.log('WRONGLY TAKEN:', to) || 1;
for (const to of [`10.0.0.1:80/x@evil.com/${secret}`, `10.0.0.1:80/${secret}?x`, `10.0.0.1:80/short`]) if (taken(to)) wrong += console.log('WRONGLY TAKEN:', to) || 1;
// Said twice: the first is the one that counts, and a public one is refused wherever it stands.
const twice = (first, second) => s.asked(`#to=${first}:80/${secret}&to=${second}:80/${secret}&k=${key}&s=gog`);
if (twice('8.8.8.8', '10.0.0.1') || twice('10.0.0.1', '8.8.8.8')?.to !== `10.0.0.1:80/${secret}`) wrong += console.log('two addresses were not read as they should be') || 1;
// A line end after the secret, and a language that is no language.
if (taken(`10.0.0.1:80/${secret}%0a`)) wrong += console.log('WRONGLY TAKEN: a line end after the secret') || 1;
for (const language of ['__proto__', 'constructor']) {
  const want = s.asked(`#to=10.0.0.5:80/${secret}&k=${key}&s=gog&l=${language}`);
  if (!want || want.language.length > 2) wrong += console.log('an odd language was not cut short') || 1;
}
if (s.asked(`#to=10.0.0.5:80/${secret}&k=short&s=gog`) || s.asked(`#to=10.0.0.5:80/${secret}&k=${key}&s=steam`)) wrong += console.log('a bad key or sign-in was taken') || 1;

// The same key, nonce and words must always seal to the same thing: vector.json holds
// one such sealing, and Crumpet Market's own test opens it.
const vector = JSON.parse(readFileSync(new URL('./vector.json', import.meta.url), 'utf8'));
const sealed = await s.seal(s.fromLetters(vector.key), vector.words, s.fromLetters(vector.nonce));
if (sealed !== vector.sealed) wrong += console.log('sealing has changed') || 1;
if (s.codeIn('https://embed.gog.com/on_login_success?origin=client&code=Abc_123-xyz') !== 'Abc_123-xyz' || s.codeIn('hello there')) wrong += console.log('the code is not found as it should be') || 1;

// The same three stores, each opened at its own address.
for (const [what, starts] of [['gog', 'https://auth.gog.com/auth?'], ['epic', 'https://www.epicgames.com/id/login?'], ['amazon', 'https://www.amazon.com/ap/signin?']]) {
  const want = s.asked(`#to=10.0.0.5:80/${secret}&k=${key}&s=${what}`);
  if (want?.what !== what || !(await s.opens(want)).startsWith(starts)) wrong += console.log('not opened as it should be:', what) || 1;
}

// A code that is typed: typed.json holds one taken apart, and Crumpet Fetch's own test
// makes the same of it.
const typed = JSON.parse(readFileSync(new URL('./typed.json', import.meta.url), 'utf8'));
const hex = (bytes) => Buffer.from(bytes).toString('hex');
for (const as of [typed.code, typed.code.toLowerCase(), typed.code.replaceAll('-', ''), ` ${typed.code.replaceAll('-', ' ')} `, typed.code.replaceAll('1', 'l').replaceAll('0', 'O')]) {
  const want = await s.askedFor(as);
  if (want?.to !== typed.to || hex(want.key) !== typed.key || want.what !== 'amazon') wrong += console.log('a typed code is not read as it should be:', as) || 1;
}
const made = await s.forAmazon(new Uint8Array(Buffer.from(typed.key, 'hex')));
if (made.serial !== typed.serial || made.verifier !== typed.verifier) wrong += console.log("Amazon's two are not what they should be") || 1;
for (const not of ['', 'hello', typed.code.slice(0, -1), typed.code + '0', typed.code.replace('G', 'H'), typed.code.replace('G', 'U'), '1111-1111-1111-1111']) {
  if (await s.askedFor(not)) wrong += console.log('WRONGLY TAKEN as a typed code:', not) || 1;
}

// Steam's: its own address and no other, whoever made the code.
if ((await s.askedFor(typed.steam))?.to !== 'https://s.team/q/1/1234567890123456789') wrong += console.log("Steam's code is not read as it should be") || 1;

const epic = '{"redirectUrl":"https://localhost/launcher/authorized?code=0123456789abcdef0123456789abcdef","authorizationCode":"0123456789abcdef0123456789abcdef","exchangeCode":null}';
if (s.codeIn(epic, 'epic') !== '0123456789abcdef0123456789abcdef' || s.codeIn('hello', 'epic') || s.codeIn('{"authorizationCode":null}', 'epic')) wrong += console.log("Epic's code is not found as it should be") || 1;
const amazon = 'https://www.amazon.com/?openid.assoc_handle=amzn&openid.oa2.authorization_code=ANabc.DEF-123&openid.mode=id_res';
if (s.codeIn(amazon, 'amazon') !== 'ANabc.DEF-123' || s.codeIn('https://www.amazon.com/', 'amazon') || s.codeIn('www.amazon.com', 'amazon')) wrong += console.log("Amazon's code is not found as it should be") || 1;

// The kinds that are no store: a key, which is had at one address, and a media server, which is
// only told of.
for (const [what, at] of [['streaming', 'https://developers.movieofthenight.com/'], ['server', '']]) {
  const want = s.asked(`#to=10.0.0.5:80/${secret}&p=${vector.lasting.tv_point}&s=${what}`);
  if (want?.what !== what || (await s.opens(want)) !== at) wrong += console.log('not opened as it should be:', what) || 1;
}
for (const not of ['constructor', '__proto__', 'toString', '']) {
  if (s.asked(`#to=10.0.0.5:80/${secret}&k=${key}&s=${not}`)) wrong += console.log('WRONGLY TAKEN as a kind:', not) || 1;
}
if (s.codeIn(' abcdEFGH0123456789== ', 'streaming') !== 'abcdEFGH0123456789==' || s.codeIn('my key is abcdEFGH0123456789', 'streaming') || s.codeIn('short', 'streaming')) wrong += console.log('a key is not found as it should be') || 1;
if (s.serverIn(' nas:8096 ', ' ana ', ' a "b" ') !== '{"address":"nas:8096","name":"ana","password":" a \\"b\\" "}' || s.serverIn('  ', 'ana', 'x') || s.serverIn('nas', 'a'.repeat(301), '')) wrong += console.log('a server is not told of as it should be') || 1;

// Every kind, as Crumpet Fetch has it: its number (the first three bits of the first letter),
// its name, and which of the two sorts of key the page takes for it.
const point = vector.lasting.tv_point;
const opensWith = (rest) => s.asked(`#to=10.0.0.5:80/${secret}&${rest}`);
if (typed.kinds.length !== 6) wrong += console.log('not every kind is there') || 1;
for (const kind of typed.kinds) {
  if ('0123456789ABCDEFGHJKMNPQRSTVWXYZ'.indexOf(kind.code[0]) >> 2 !== kind.number || (await s.askedFor(kind.code))?.what !== kind.s) wrong += console.log('a typed code is not of the kind it should be:', kind.s) || 1;
  const [withKey, withPoint] = [opensWith(`k=${key}&s=${kind.s}`), opensWith(`p=${point}&s=${kind.s}`)];
  if (!!withKey !== (!kind.lasts && kind.s !== 'steam') || !!withPoint !== kind.lasts) wrong += console.log('WRONGLY TAKEN or refused, by its sort of key:', kind.s) || 1;
  if (opensWith(`k=${key}&p=${point}&s=${kind.s}`)) wrong += console.log('WRONGLY TAKEN with both sorts of key:', kind.s) || 1;
}

// What stays good for long is sealed to a public key: always the same with the same keys and
// nonce (Crumpet Fetch's own test opens it), and never the same with new ones.
const { subtle } = globalThis.crypto;
const curve = { name: 'ECDH', namedCurve: 'P-256' };
async function pairOf(secret, open) {
  const whole = s.fromLetters(open);
  const jwk = { kty: 'EC', crv: 'P-256', x: s.toLetters(whole.slice(1, 33)), y: s.toLetters(whole.slice(33)) };
  return { publicKey: await subtle.importKey('jwk', jwk, curve, true, []), privateKey: await subtle.importKey('jwk', { ...jwk, d: secret }, curve, false, ['deriveBits']) };
}
const last = vector.lasting;
const tvs = s.fromLetters(last.tv_point);
if ((await s.sealTo(tvs, last.what, last.words, await pairOf(last.page_secret, last.page_point), s.fromLetters(last.nonce))) !== last.sealed) wrong += console.log('sealing to a public key has changed') || 1;
const fresh = async () => (await s.sealTo(tvs, last.what, last.words)).slice(0, 80);
if ((await fresh()) === (await fresh())) wrong += console.log('the page used a pair of keys twice') || 1;

// The TV's side of it, and somebody who has only the two addresses a phone's history keeps:
// they try every 32 bytes in them as the key, and as what the two sides would have agreed on.
const text = new TextEncoder();
async function openedWith(bytes, sealed) {
  try {
    const way = await subtle.importKey('raw', bytes, 'AES-GCM', false, ['decrypt']);
    return new TextDecoder().decode(await subtle.decrypt({ name: 'AES-GCM', iv: sealed.slice(0, 12) }, way, sealed.slice(12)));
  } catch {
    return null;
  }
}
async function agreedOn(shared, what, tv, page) {
  const from = await subtle.importKey('raw', shared, 'HKDF', false, ['deriveBits']);
  const info = Buffer.concat([text.encode(`${what}\n`), tv, page]);
  return new Uint8Array(await subtle.deriveBits({ name: 'HKDF', hash: 'SHA-256', salt: text.encode('crumpet-market sealed to a TV, 1'), info }, from, 256));
}
async function theTvOpens(sent, what) {
  const bytes = s.fromLetters(sent);
  const page = bytes.slice(0, 65);
  const own = await pairOf(last.tv_secret, last.tv_point);
  const shared = await subtle.deriveBits({ name: 'ECDH', public: await subtle.importKey('raw', page, curve, false, []) }, own.privateKey, 256);
  return openedWith(await agreedOn(shared, what, tvs, page), bytes.slice(65));
}
async function theHistoryOpens(page, onward, what) {
  const sent = s.fromLetters(onward.split('?d=')[1]);
  const shown = s.fromLetters(/[&]([kp])=([^&]*)/.exec(page)[2]);
  for (const from of [shown, sent]) {
    for (let at = 0; at + 32 <= from.length; at += 1) {
      const some = from.slice(at, at + 32);
      for (const start of [0, 65]) {
        const found = (await openedWith(some, sent.slice(start))) ?? (await openedWith(await agreedOn(some, what, shown, sent.slice(0, 65)), sent.slice(start)));
        if (found !== null) return found;
      }
    }
  }
  return null;
}
for (const [what, words] of [['server', last.words], ['streaming', 'abcdEFGH0123456789==']]) {
  const page = `https://example.org/signin/#to=10.0.0.5:80/${secret}&p=${point}&s=${what}&l=en`;
  const want = s.asked(page.split('#')[1]);
  const onward = s.onward(want.to, await s.sealFor(want, words));
  const sent = onward.split('?d=')[1];
  if ((await theTvOpens(sent, what)) !== words) wrong += console.log('the TV cannot open what was sealed for it:', what) || 1;
  if ((await theTvOpens(sent, 'other')) !== null) wrong += console.log('OPENED as another kind:', what) || 1;
  if ((await theHistoryOpens(page, onward, what)) !== null) wrong += console.log("OPENED with what is in the phone's history:", what) || 1;
}
// (The same reader does open a store's one-time code, which is why no more than that is sealed so.)
const store = `https://example.org/signin/#to=10.0.0.5:80/${secret}&k=${key}&s=gog&l=en`;
const stores = s.asked(store.split('#')[1]);
if ((await theHistoryOpens(store, s.onward(stores.to, await s.sealFor(stores, 'one-time-code_1')), 'gog')) !== 'one-time-code_1') wrong += console.log('the reader of the history does not read') || 1;

// No key of a TV's: too short or long, written in another form, and a point off the curve, which
// only the browser notices, before anything is sealed.
const other = (at, to) => s.toLetters(tvs.map((byte, place) => (place === at ? to : byte)));
for (const not of ['', 'short', s.toLetters(tvs.slice(0, 33)), s.toLetters(tvs.slice(0, 64)), `${point}AAAA`, other(0, 2), other(0, 0), `${point}%3D`, `${point.slice(0, -1)}!`]) {
  if (opensWith(`p=${not}&s=server`)) wrong += console.log("WRONGLY TAKEN as a TV's key:", not) || 1;
}
for (const off of [other(64, tvs[64] ^ 1), other(1, tvs[1] ^ 1)]) {
  const sealed = await s.sealFor(opensWith(`p=${off}&s=server`), last.words).catch(() => null);
  if (sealed !== null) wrong += console.log('SEALED to a point that is not on the curve') || 1;
}

// The page's words: every language says as many things as English does, and none of them nothing.
const page = readFileSync(new URL('./page.js', import.meta.url), 'utf8');
for (const name of ['WORDS', 'OWN']) {
  const said = new Function(`${page.slice(page.indexOf(`const ${name} = {`)).split('\n};')[0]}\n}; return ${name};`)();
  if (Object.keys(said).length !== 12) wrong += console.log(`${name} is not in twelve languages`) || 1;
  for (const [language, texts] of Object.entries(said)) {
    if (texts.length !== said.en.length || texts.some((text) => !text)) wrong += console.log(`${name} lacks something in ${language}`) || 1;
  }
}

console.log(wrong ? `${wrong} wrong` : 'seal.js does what it should');
process.exit(wrong ? 1 : 0);
