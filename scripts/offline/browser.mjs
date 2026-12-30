// Exercise the rendered manual with an empty profile and a local DevTools pipe.
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {existsSync, mkdtempSync, rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';

const base = new URL(process.argv[2]);
assert(base.href === process.argv[2] && base.href === 'http://127.0.0.1:' + base.port + '/manual/');
const chrome = {
  linux: ['/usr/bin/google-chrome', '/usr/bin/chromium'],
  darwin: ['/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'],
  win32: ['C:/Program Files/Google/Chrome/Application/chrome.exe',
          'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe']
}[process.platform]?.find(existsSync);
assert(chrome, 'Chrome unavailable');
const profile = mkdtempSync(join(tmpdir(), 'blodbok-browser-'));
const browser = spawn(chrome, [
  '--headless=new', '--remote-debugging-pipe', '--user-data-dir=' + profile,
  '--disable-background-networking', '--disable-component-update', '--disable-extensions',
  '--disable-default-apps', '--disable-sync', '--disable-domain-reliability',
  '--metrics-recording-only', '--no-first-run', '--no-default-browser-check',
  '--password-store=basic', '--use-mock-keychain', '--disable-quic', '--proxy-server=http://offline.invalid:9',
  '--proxy-bypass-list=<-loopback>;127.0.0.1:' + base.port,
  '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1', 'about:blank'
], {stdio: ['ignore', 'ignore', 'ignore', 'pipe', 'pipe']});

let stage = 'startup';
const closed = once(browser, 'close');
const failure = Promise.withResolvers();
const pending = new Map();
let sequence = 0, session, buffer = '';
function send(method, params = {}, sessionId = session) {
  const id = ++sequence, call = Promise.withResolvers();
  pending.set(id, call);
  browser.stdio[3].write(JSON.stringify({id, method, params, sessionId: sessionId ?? undefined}) + '\0');
  return call.promise;
}

// CDP issues Network events even for some requests rejected before Fetch
// interception (e.g. CSP). Treat either observation and any lost command as fatal.
const probe = 'https://192.0.2.1/forbidden';
const active = new Set(), received = new Set();
let probing = true, attempted = 0, blocked = 0, rejected = 0, continued = 0;
let requests = 0, responses = 0;
let loaded, detached;
function observe({method, params: p, sessionId}) {
  if (method === 'Target.detachedFromTarget' && p.sessionId === session) {
    assert(detached);
    detached.resolve();
    return;
  }
  if (!session || sessionId !== session) return;
  switch (method) {
    case 'Target.attachedToTarget':
    case 'Page.windowOpen':
    case 'Runtime.exceptionThrown':
    case 'Network.webSocketCreated':
    case 'Network.webTransportCreated':
    case 'Inspector.targetCrashed':
      throw Error('unexpected page activity');
    case 'Page.loadEventFired':
      loaded?.resolve();
      break;
    case 'Network.requestWillBeSent':
      assert(!p.redirectResponse);
      if (probing) {
        assert.equal(p.request.url, probe);
        attempted++;
      } else {
        assert.equal(new URL(p.request.url).origin, base.origin);
        requests++;
      }
      active.add(p.requestId);
      break;
    case 'Fetch.requestPaused': {
      const local = new URL(p.request.url).origin === base.origin;
      const reply = local
        ? send('Fetch.continueRequest', {requestId: p.requestId})
        : send('Fetch.failRequest', {requestId: p.requestId, errorReason: 'BlockedByClient'});
      reply.catch(failure.reject);
      if (probing) {
        assert.equal(p.request.url, probe);
        blocked++;
      } else {
        assert(local);
        continued++;
      }
      break;
    }
    case 'Network.responseReceived':
      assert(!probing && active.has(p.requestId));
      assert.equal(p.response.status, 200);
      responses++;
      assert.equal(new URL(p.response.url).origin, base.origin);
      received.add(p.response.url);
      break;
    case 'Network.loadingFailed':
      assert(probing && active.delete(p.requestId));
      rejected++;
      break;
    case 'Network.loadingFinished':
      assert(active.delete(p.requestId));
      break;
  }
}

browser.stdio[3].on('error', failure.reject);
browser.stdio[4].on('error', failure.reject).setEncoding('utf8').on('data', chunk => {
  buffer += chunk;
  try {
    for (let i; (i = buffer.indexOf('\0')) >= 0;) {
      const msg = JSON.parse(buffer.slice(0, i));
      buffer = buffer.slice(i + 1);
      if (!msg.id) {
        observe(msg);
      } else {
        const call = pending.get(msg.id);
        pending.delete(msg.id);
        if (msg.error) call.reject(Error('DevTools command failed'));
        else call.resolve(msg.result);
      }
    }
  } catch (error) {
    failure.reject(error);
  }
});

async function evaluate(fn, ...args) {
  const expression = '(' + fn.toString() + ')(...' + JSON.stringify(args) + ')';
  const response = await send('Runtime.evaluate', {expression, awaitPromise: true, returnByValue: true});
  assert(!response.exceptionDetails);
  return response.result.value;
}

async function navigate(url, action = () => send('Page.navigate', {url})) {
  loaded = Promise.withResolvers();
  await action();
  await loaded.promise;
  assert.equal(await evaluate(() => location.href), url);
  if (url.includes('#')) {
    assert(await evaluate(async () => {
      // Fragment scrolling runs after the load event and layout.
      await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      return document.querySelector('article h2#colour-key:target')?.firstChild.textContent === 'Colour key';
    }));
  }
}

async function checkFont(family) {
  assert(await evaluate(async family => {
    await document.fonts.ready;
    const css = getComputedStyle(document.querySelector('article p')).fontFamily;
    return css.split(',')[0] === family &&
      [...document.fonts].some(face => face.family === family && face.status === 'loaded');
  }, family));
  // Loaded faces alone do not prove Chrome drew any glyphs with a web font.
  const {root} = await send('DOM.getDocument');
  const {nodeId} = await send('DOM.querySelector', {nodeId: root.nodeId, selector: 'article p'});
  const {fonts} = await send('CSS.getPlatformFontsForNode', {nodeId});
  assert(fonts.some(font => font.isCustomFont && font.glyphCount > 0));
}

async function exercise() {
  const {product} = await send('Browser.getVersion');
  assert.match(product, /^(?:Headless)?Chrome\/[\d.]+$/);
  console.log('browser_version ' + product);
  const {targetId} = await send('Target.createTarget', {url: 'about:blank'});
  session = (await send('Target.attachToTarget', {targetId, flatten: true})).sessionId;
  await send('Target.setAutoAttach', {autoAttach: true, waitForDebuggerOnStart: true, flatten: true});
  for (const domain of ['Page', 'Runtime', 'DOM', 'CSS', 'Network']) await send(domain + '.enable');
  await send('Network.setCacheDisabled', {cacheDisabled: true});
  await send('Fetch.enable', {patterns: [{urlPattern: '*', requestStage: 'Request'}]});

  stage = 'forbidden request control';
  assert(await evaluate(url => fetch(url, {mode: 'no-cors'}).then(() => false, () => true), probe));
  assert.deepEqual([attempted, blocked, rejected, active.size], [1, 1, 1, 0]);
  probing = false;

  stage = 'home images';
  await navigate(base.href);
  assert(await evaluate(async () => {
    const images = [...document.querySelectorAll('article img')];
    await Promise.all(images.map(image => image.decode()));
    return images.length === 2 && images[0].naturalWidth === 480 && images[0].naturalHeight === 144 &&
      images[0].getAttribute('src') === '/manual/assets/media/lamps.svg' &&
      images[1].matches('figure.diagram img[src="/manual/assets/diagram-0.svg"]') &&
      images.every(image => image.naturalWidth && image.width && image.height);
  }));
  stage = 'home font';
  await checkFont('Inter');

  stage = 'local search';
  const east = base.href + 'east/#colour-key', west = base.href + 'west/#colour-key';
  await evaluate(() => document.querySelector('.find').click());
  assert(await evaluate(() => document.activeElement.id === 'bb-query'));
  await send('Input.insertText', {text: 'saffron'});
  const hits = await evaluate(async () => {
    while (!document.querySelector('#bb-results a small')?.textContent.includes('saffron')) {
      await new Promise(requestAnimationFrame);
    }
    return [...document.querySelectorAll('#bb-results a')].map(link => link.href).sort();
  });
  assert.deepEqual(hits, [east, west]);
  stage = 'result navigation';
  await navigate(east, () => evaluate(() => document.querySelector('#bb-results a').click()));
  await checkFont('Station');
  stage = 'direct fragment';
  await navigate(west);
  await checkFont('Station');
  for (const asset of ['inter.woff2', 'media/fonts/inter.woff2',
                       'media/lamps.svg', 'diagram-0.svg', 'search.json']) {
    assert(received.has(base.href + 'assets/' + asset));
  }

  stage = 'shutdown';
  while (active.size || pending.size) await delay(20, null, {ref: false});
  assert(continued > 0 && continued === requests && requests === responses);
  detached = Promise.withResolvers();
  await send('Target.closeTarget', {targetId}, null);
  await detached.promise;
  await send('Browser.close', {}, null);
  assert.deepEqual(await closed, [0, null]);
  assert(!buffer.length && !pending.size && !active.size);
}

try {
  await Promise.race([exercise(), failure.promise, delay(60000, null, {ref: false}).then(() => {
    throw Error('browser timeout');
  })]);
  console.log('browser blocked_probe=1 local_requests=' + continued +
              ' external_attempts=0 hits=2 fragments=2 images=2 fonts=2');
} catch {
  console.error('Offline browser observation failed during ' + stage);
  process.exitCode = 1;
} finally {
  if (browser.exitCode === null && browser.signalCode === null) browser.kill('SIGKILL');
  await closed.catch(() => {});
  rmSync(profile, {recursive: true, force: true, maxRetries: 5, retryDelay: 100});
}
