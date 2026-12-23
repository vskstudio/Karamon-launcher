import { api } from '../../state/api';
import { config } from '../../state/config';
import { log } from '../../state/console';
import { takeConsentRequest } from '../../state/notices';
import { toast } from '../../ui';
import { reportResultMessage } from './ReportMessages';

export interface ConsentAnswer {
  reportId: string;
  send: boolean;
  always: boolean;
}

function announceFailure(text: string): void {
  toast(text, 'error');
  log(text, 'error');
}

export async function answerConsent(answer: ConsentAnswer): Promise<void> {
  takeConsentRequest(answer.reportId);
  try {
    const result = await api.answerReportConsent(answer);
    if (answer.always && !result.autoSendNotSaved && config.value) config.value = { ...config.value, autoSendReports: true };
    const message = reportResultMessage(result);
    if (answer.send && message) {
      const tone = message.tone === 'ok' ? 'success' : 'info';
      toast(message.text, tone);
      log(message.text, tone);
    }
    if (result.autoSendNotSaved) announceFailure(`Envoi automatique non enregistré : ${result.autoSendNotSaved}`);
  } catch (error) {
    announceFailure(`Réponse au rapport impossible : ${error instanceof Error ? error.message : String(error)}`);
  }
}
