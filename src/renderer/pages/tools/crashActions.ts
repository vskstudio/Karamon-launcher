import type { CrashReport } from '../../../ipc/contract';
import { api } from '../../state/api';
import { toast } from '../../ui';
import { errorText } from './errorText';

export async function copyCrash(report: CrashReport): Promise<void> {
  try {
    await api.copyCrash(report.name);
    toast('Rapport copié, colle-le sur Discord.');
  } catch (error) {
    toast(errorText(error), 'error');
  }
}

export async function revealCrash(report: CrashReport): Promise<void> {
  try {
    await api.revealCrash(report.name);
  } catch (error) {
    toast(errorText(error), 'error');
  }
}
