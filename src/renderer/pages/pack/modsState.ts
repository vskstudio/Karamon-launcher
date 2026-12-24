import type { ModsListResult } from '../../../ipc/contract';

export type ModsState = { status: 'loading' } | { status: 'ready'; data: ModsListResult } | { status: 'error' };
