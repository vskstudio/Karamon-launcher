<script lang="ts">
  import type { ReportConsentRequest } from '../../../ipc/contract';
  import { takeConsentRequest } from '../../state/notices';
  import { Button, Checkbox, Dialog } from '../../ui';
  import { answerConsent } from './answerConsent';
  import { CONSENT_TEXT } from './ReportMessages';
  import './ReportConsentDialog.css';

  interface ConsentRequestDialogProps {
    request: ReportConsentRequest;
  }

  const { request }: ConsentRequestDialogProps = $props();
  const reportId = $derived(request.reportId);
  let always = $state(false);
</script>

<Dialog open onclose={() => takeConsentRequest(reportId)} title={CONSENT_TEXT.title} description={CONSENT_TEXT.question}>
  {#if request.summary.length > 0}
    <ul class="report-consent__summary selectable">
      {#each request.summary.slice(0, 3) as line, index (index)}
        <li>{line}</li>
      {/each}
    </ul>
  {/if}
  <p class="report-consent__detail">{CONSENT_TEXT.detail}</p>
  <Checkbox checked={always} onchange={(checked) => (always = checked)}>{CONSENT_TEXT.always}</Checkbox>
  {#snippet footer()}
    <Button variant="ghost" onclick={() => void answerConsent({ reportId, send: false, always: false })}>{CONSENT_TEXT.later}</Button>
    <Button variant="primary" onclick={() => void answerConsent({ reportId, send: true, always })}>{CONSENT_TEXT.send}</Button>
  {/snippet}
</Dialog>
