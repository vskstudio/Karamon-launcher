const FABRIC_VERSION = /^\d{1,4}\.\d{1,4}\.\d{1,4}$/;

export function parseFabricVersion(value: unknown): string | null {
  return typeof value === 'string' && FABRIC_VERSION.test(value) ? value : null;
}
