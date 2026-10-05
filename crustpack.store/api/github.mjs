// Forwards the two GitHub sign-in requests a browser cannot make itself.
//
// github.com/login/device/code and github.com/login/oauth/access_token send no
// CORS headers, so a page cannot read their answers. Everything else the site
// does goes straight to api.github.com, which does send them — this function
// exists only to get past that one gap.
//
// It is a proxy for exactly two requests and nothing else. It holds no client
// secret, because the device flow does not use one: a client id is public, and
// on its own it can do nothing without someone approving a code on github.com.
//
// Setting it up:
//   1. https://github.com/settings/applications/new, and tick "Enable Device
//      Flow" — it is off by default, and the sign-in 404s without it.
//   2. Put the client id in the GITHUB_CLIENT_ID environment variable of the
//      Vercel project. It is not a secret, but it differs per deployment, so
//      it does not belong in the repository.
//
// Without GITHUB_CLIENT_ID this answers 501, and the site tells people to
// publish with `crust pkg publish --submit` instead.
//
// The .mjs extension is load-bearing: this is an ES module, and a .js file is
// only treated as one when something else declares it. There is no package.json
// in what gets deployed, so the extension is what says it.

const DEVICE_CODE_URL = 'https://github.com/login/device/code';
const ACCESS_TOKEN_URL = 'https://github.com/login/oauth/access_token';

// Enough to fork a public repository and open a pull request against it.
const SCOPE = 'public_repo';

export default async function handler(request, response) {
  // The site is served from the same origin, so this needs no CORS of its own
  // beyond the preflight a JSON POST triggers.
  response.setHeader('Access-Control-Allow-Origin', request.headers.origin || '*');
  response.setHeader('Access-Control-Allow-Headers', 'Content-Type, Accept');
  response.setHeader('Access-Control-Allow-Methods', 'POST, OPTIONS');
  response.setHeader('Cache-Control', 'no-store');

  if (request.method === 'OPTIONS') {
    return response.status(204).end();
  }
  if (request.method !== 'POST') {
    return response.status(405).json({ error: 'post_only' });
  }

  const clientId = process.env.GITHUB_CLIENT_ID;
  if (!clientId) {
    return response.status(501).json({
      error: 'not_configured',
      error_description:
        'This deployment has no GITHUB_CLIENT_ID, so there is no GitHub app to sign in to.',
    });
  }

  const action = request.query.action;
  let url;
  let body;

  if (action === 'device') {
    url = DEVICE_CODE_URL;
    body = { client_id: clientId, scope: SCOPE };
  } else if (action === 'token') {
    // The device code the browser was given a moment ago. Nothing else from
    // the request is passed on: the client id and the grant type are set here,
    // so this cannot be turned into a general-purpose proxy.
    const deviceCode = (request.body || {}).device_code;
    if (typeof deviceCode !== 'string' || !deviceCode) {
      return response.status(400).json({ error: 'missing_device_code' });
    }
    url = ACCESS_TOKEN_URL;
    body = {
      client_id: clientId,
      device_code: deviceCode,
      grant_type: 'urn:ietf:params:oauth:grant-type:device_code',
    };
  } else {
    return response.status(400).json({ error: 'unknown_action' });
  }

  try {
    const upstream = await fetch(url, {
      method: 'POST',
      headers: { Accept: 'application/json', 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    });
    const text = await upstream.text();
    let parsed;
    try {
      parsed = JSON.parse(text);
    } catch {
      // A client id GitHub has never heard of comes back as an HTML 404.
      parsed = { error: 'bad_response', error_description: text.slice(0, 200) };
    }
    // The token never goes anywhere but back to the browser that asked, and
    // this function keeps no record of it.
    return response.status(upstream.status).json(parsed);
  } catch (error) {
    return response.status(502).json({ error: 'upstream_unreachable', error_description: String(error) });
  }
}
