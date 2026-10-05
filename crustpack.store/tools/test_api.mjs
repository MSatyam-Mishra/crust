// Exercises api/github.mjs the way Vercel calls it.
//
//     node crustpack.store/tools/test_api.mjs
//
// The last two checks reach github.com; everything before them is offline.
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const HERE = dirname(fileURLToPath(import.meta.url));
const FUNCTION = join(HERE, '..', 'app', 'web', 'api', 'github.mjs');
const handler = (await import('file://' + FUNCTION)).default;

function fakeResponse() {
  const out = { status: 0, body: null, headers: {} };
  return {
    out,
    setHeader(k, v) {
      out.headers[k] = v;
    },
    status(code) {
      out.status = code;
      return this;
    },
    json(body) {
      out.body = body;
      return this;
    },
    end() {
      return this;
    },
  };
}

let failures = 0;
function check(name, condition, detail) {
  if (condition) {
    console.log(`  ok   ${name}`);
  } else {
    failures += 1;
    console.log(`  FAIL ${name}`, detail ?? '');
  }
}

async function call(request) {
  const response = fakeResponse();
  await handler({ method: 'POST', query: {}, headers: {}, body: {}, ...request }, response);
  return response.out;
}

// Without a client id it must say so rather than reaching GitHub.
delete process.env.GITHUB_CLIENT_ID;
let r = await call({ query: { action: 'device' } });
check('no client id answers 501', r.status === 501, r);
check('and names the variable', JSON.stringify(r.body).includes('GITHUB_CLIENT_ID'), r.body);

process.env.GITHUB_CLIENT_ID = 'Iv1.doesnotexist0000';

// The proxy forwards exactly two actions and nothing else.
r = await call({ query: { action: 'something_else' } });
check('an unknown action is refused', r.status === 400 && r.body.error === 'unknown_action', r);

r = await call({ method: 'GET', query: { action: 'device' } });
check('GET is refused', r.status === 405, r);

r = await call({ method: 'OPTIONS', query: { action: 'device' } });
check('the preflight is answered', r.status === 204, r);

// A token request without a device code never reaches GitHub.
r = await call({ query: { action: 'token' }, body: {} });
check('a token request needs a device code', r.status === 400 && r.body.error === 'missing_device_code', r);

r = await call({ query: { action: 'token' }, body: { device_code: 42 } });
check('and it has to be a string', r.status === 400, r);

// Against real github.com: a client id it has never heard of.
r = await call({ query: { action: 'device' } });
check('an unknown app comes back as GitHub saw it', r.status === 404, r);
check('and the reason is passed through, not swallowed', r.body !== null, r.body);

// A client secret is never read, because the device flow has none.
const source = await (await import('node:fs/promises')).readFile(FUNCTION, 'utf8');
check('the function reads no client secret', !source.includes('CLIENT_SECRET'), 'it should not need one');

console.log(failures === 0 ? '\nall ok' : `\n${failures} failed`);
process.exit(failures === 0 ? 0 : 1);
