import { api } from '../state/api';
import { IconButton } from '../ui';

export function WindowButtons({ class: className }: { class: string }) {
  return (
    <>
      <IconButton glyph="minimize" label="Réduire" onClick={() => api.minimize()} class={className} />
      <IconButton glyph="maximize" label="Agrandir" onClick={() => api.maximize()} class={className} />
      <IconButton glyph="close" label="Fermer" tone="danger" onClick={() => api.close()} class={className} />
    </>
  );
}
