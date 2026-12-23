export const DISK_FULL_MESSAGE = "Il n'y a plus de place sur le disque. Libère au moins 5 Go, puis réessaie.";

const DISK_FULL_CODES = new Set(['ENOSPC', 'EDQUOT']);
const DISK_CODES = new Set([...DISK_FULL_CODES, 'EROFS', 'EACCES', 'EPERM', 'EBUSY']);

function errorCode(error: unknown): string {
  return (error as NodeJS.ErrnoException | null)?.code ?? '';
}

export function isDiskFull(error: unknown): boolean {
  return DISK_FULL_CODES.has(errorCode(error));
}

export function isDiskError(error: unknown): boolean {
  return DISK_CODES.has(errorCode(error));
}

export function isLastingDiskError(error: unknown): boolean {
  return isDiskFull(error) || errorCode(error) === 'EROFS';
}

export function readableError(error: unknown): string {
  if (isDiskFull(error)) return DISK_FULL_MESSAGE;
  return error instanceof Error ? error.message : String(error);
}
