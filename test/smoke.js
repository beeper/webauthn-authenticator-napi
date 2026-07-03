const assert = require('node:assert/strict')

const binding = require('..')

assert.equal(typeof binding.supportedBackends, 'function')
assert.equal(typeof binding.cableGetTunnelDomain, 'function')
assert.equal(typeof binding.win10SupportsCable, 'function')
assert.ok(Array.isArray(binding.supportedBackends()))

const googleTunnel = binding.cableGetTunnelDomain(0)
if (googleTunnel !== null) {
  assert.equal(typeof googleTunnel, 'string')
  assert.ok(googleTunnel.length > 0)
}
