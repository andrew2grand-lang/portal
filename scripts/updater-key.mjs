// Update keys and their signatures carry a key id (all public), which the
// key rotation checks (docs/RELEASING.md, "Rotating the update key").
// A Tauri public key or .sig is base64 of a minisign text file; its second
// line is base64 of 2 bytes of algorithm, the 8-byte key id (little-endian),
// then the key or the signature. The id is printed the way minisign prints it.
export function keyId(b64) {
  const lines = Buffer.from(String(b64).trim(), 'base64').toString('utf8').split('\n')
  const blob = Buffer.from(lines[1] ?? '', 'base64')
  if (blob.length < 42 || !/^(Ed|ED)$/.test(blob.subarray(0, 2).toString('latin1'))) {
    throw new Error('not a minisign public key or signature')
  }
  return Buffer.from(blob.subarray(2, 10)).reverse().toString('hex').toUpperCase()
}
