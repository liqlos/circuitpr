'use strict';
const fs = require('node:fs');
const path = require('node:path');
function inside(root, relative) {
  if (typeof relative !== 'string' || !relative || relative.includes('\0') || path.isAbsolute(relative) || relative.split(/[\\/]/).includes('..')) throw Error('Invalid workspace path');
  const base = fs.realpathSync(root);
  const target = fs.realpathSync(path.resolve(base, relative));
  const rel = path.relative(base, target);
  if (!rel || rel.startsWith('..' + path.sep) || rel === '..' || path.isAbsolute(rel)) throw Error('Path outside workspace');
  return target;
}
function endpoint(line) {
  const m = /^CIRCUIT_URL=(http:\/\/127\.0\.0\.1:\d+\/)\s*$/.exec(line);
  if (!m) return null;
  try {
    const u = new URL(m[1]);
    if (!u.port || Number(u.port) > 65535) return null;
    return u;
  } catch { return null; }
}
function location(query) {
  const n = Number(query.get('line') || 1);
  const end = Number(query.get('end') || n);
  if (!Number.isSafeInteger(n) || n < 1 || !Number.isSafeInteger(end) || end < n) throw Error('Invalid line range');
  return {file: query.get('file'), line:n, end, rev:query.get('rev')};
}
module.exports = {inside, endpoint, location};
