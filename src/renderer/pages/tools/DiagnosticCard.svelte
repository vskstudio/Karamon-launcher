<script lang="ts">
  import { reportResultMessage } from '../../features/reports/ReportMessages';
  import { api } from '../../state/api';
  import { log } from '../../state/console';
  import { Button, Panel, toast } from '../../ui';

  let sending = $state(false);
  let result = $state<string | null>(null);

  async function send(): Promise<void> {
    sending = true;
    try {
      const message = reportResultMessage(await api.sendManualReport());
      if (!message) return;
      const tone = message.tone === 'ok' ? 'success' : 'info';
      result = message.text;
      toast(message.text, tone);
      log(message.text, tone);
    } catch {
      result = null;
    } finally {
      sending = false;
    }
  }
</script>

<Panel padding="lg" title="Un souci ?" class="tools__card">
  <p class="tools__report-text">Envoie tes logs, anonymisés, à l’équipe Karamon pour qu’on t’aide.</p>
  {#if result}<p class="tools__report-result" role="status">{result}</p>{/if}
  <div class="tools__card-actions">
    <Button size="sm" loading={sending} onclick={() => void send()}>Envoyer mes logs</Button>
  </div>
</Panel>
