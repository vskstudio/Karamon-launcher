import { createHash, createPublicKey, verify } from 'node:crypto';

const PREHASHED = 'ED';
const TRUSTED_COMMENT = 'trusted comment: ';
const ED25519_DER_PREFIX = Buffer.from('302a300506032b6570032100', 'hex');

const minisignLines = (encoded: string): string[] => Buffer.from(encoded, 'base64').toString('utf8').split('\n');

export function isSignedBy(publicKey: string, content: Buffer, signature: string): boolean {
  const key = Buffer.from(minisignLines(publicKey)[1] ?? '', 'base64');
  const [, sealed = '', comment = '', commentSeal = ''] = minisignLines(signature);
  const seal = Buffer.from(sealed, 'base64');
  if (key.length !== 42 || seal.length !== 74 || !comment.startsWith(TRUSTED_COMMENT)) return false;
  if (seal.toString('latin1', 0, 2) !== PREHASHED || !seal.subarray(2, 10).equals(key.subarray(2, 10))) return false;

  const verifier = createPublicKey({ key: Buffer.concat([ED25519_DER_PREFIX, key.subarray(10)]), format: 'der', type: 'spki' });
  const contentSeal = seal.subarray(10);
  const signedComment = Buffer.concat([contentSeal, Buffer.from(comment.slice(TRUSTED_COMMENT.length))]);
  return (
    verify(null, createHash('blake2b512').update(content).digest(), verifier, contentSeal) &&
    verify(null, signedComment, verifier, Buffer.from(commentSeal, 'base64'))
  );
}
