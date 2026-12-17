#!/usr/bin/env node
// Minimal Sunshine-compatible HTTPS mock for the PX-2 integration tests.
// It presents a test certificate, accepts any client certificate, records the
// request paths, and serves the small XML subset the client consumes.
import fs from 'node:fs';
import https from 'node:https';

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
function readArg(name) {
  const index = process.argv.indexOf(`--${name}`);
  if (index === -1 || index + 1 >= process.argv.length) {
    throw new Error(`missing --${name}`);
  }
  return process.argv[index + 1];
}

const cert = fs.readFileSync(readArg('cert'));
const key = fs.readFileSync(readArg('key'));
const port = Number(readArg('port'));
const uniqueid = readArg('uniqueid');
const pairStatus = readArg('pair-status');
const currentGame = readArg('current-game');
const requestLog = readArg('request-log');
const readyFile = readArg('ready-file');

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
function send(res, status, body) {
  res.statusCode = status;
  res.setHeader('content-type', 'text/xml');
  res.end(body);
}

const server = https.createServer(
  { key, cert, requestCert: true, rejectUnauthorized: false },
  (req, res) => {
    const path = req.url.split('?')[0];
    fs.appendFileSync(requestLog, `${path}\n${req.url}\n`);
    if (path === '/serverinfo') {
      send(res, 200, `<root status_code="200"><hostname>sh03</hostname><uniqueid>${uniqueid}</uniqueid><PairStatus>${pairStatus}</PairStatus><appversion>7.1.431.-1</appversion><GfeVersion>3.23.0.74</GfeVersion><currentgame>${currentGame}</currentgame><ServerCodecModeSupport>256</ServerCodecModeSupport><HttpsPort>${port}</HttpsPort><ExternalPort>${port}</ExternalPort></root>`);
      return;
    }
    if (path === '/applist') {
      send(res, 200, '<root status_code="200"><App><AppTitle>Desktop</AppTitle><ID>1</ID></App></root>');
      return;
    }
    if (path === '/resume') {
      send(res, 503, '<root status_code="503"/>');
      return;
    }
    if (path === '/cancel') {
      send(res, 200, '<root status_code="200"/>');
      return;
    }
    if (path === '/launch') {
      send(res, 200, '<root status_code="200"><gamesession>1</gamesession><sessionUrl0>rtsp://127.0.0.1:48010</sessionUrl0></root>');
      return;
    }
    send(res, 404, '<root status_code="404"/>');
  },
);

server.listen(port, '127.0.0.1', () => {
  fs.writeFileSync(readyFile, 'ready');
});

// [::TICKET::] PX-2, PX-1 changes. Details: `node "$(git rev-parse --show-toplevel)/.claude/scripts/tickets/show-ticket-context.js" --ticket-key='(PX-2|PX-1)' --for-spec --no-implementation-order`.
function shutdown() {
  server.close(() => process.exit(0));
}

process.on('SIGTERM', shutdown);
process.on('SIGINT', shutdown);
