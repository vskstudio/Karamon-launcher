type CloseHandler = () => void;

interface Layer {
  token: symbol;
  close: CloseHandler;
}

const layers: Layer[] = [];

function closeTopLayerOnEscape(event: KeyboardEvent): void {
  if (event.key !== 'Escape') return;
  const top = layers.at(-1);
  if (!top) return;
  event.preventDefault();
  event.stopPropagation();
  top.close();
}

document.addEventListener('keydown', closeTopLayerOnEscape, true);

export function isTopLayer(token: symbol): boolean {
  return layers.at(-1)?.token === token;
}

export function pushOverlayLayer(close: CloseHandler, token = Symbol('overlay')): () => void {
  const layer: Layer = { token, close };
  layers.push(layer);
  return () => {
    const index = layers.indexOf(layer);
    if (index !== -1) layers.splice(index, 1);
  };
}

const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

function trapFocus(container: HTMLElement, token: symbol): () => void {
  const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  const first = container.querySelector<HTMLElement>('[data-autofocus]') ?? container.querySelector<HTMLElement>(FOCUSABLE);
  (first ?? container.querySelector<HTMLElement>('[aria-modal]') ?? container).focus();

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== 'Tab' || !isTopLayer(token)) return;
    const focusables = [...container.querySelectorAll<HTMLElement>(FOCUSABLE)];
    if (focusables.length === 0) {
      event.preventDefault();
      return;
    }
    const head = focusables[0];
    const tail = focusables.at(-1);
    if (event.shiftKey && document.activeElement === head) {
      event.preventDefault();
      tail?.focus();
    } else if (!event.shiftKey && document.activeElement === tail) {
      event.preventDefault();
      head?.focus();
    }
  };
  document.addEventListener('keydown', onKeyDown);
  return () => {
    document.removeEventListener('keydown', onKeyDown);
    if (previous?.isConnected) previous.focus();
  };
}

export function raiseToBody(element: HTMLElement): () => void {
  document.body.append(element);
  return () => element.remove();
}

export function openModalLayer(container: HTMLElement, close: CloseHandler, token = Symbol('modal')): () => void {
  const lower = raiseToBody(container);
  const popLayer = pushOverlayLayer(close, token);
  const releaseFocus = trapFocus(container, token);
  return () => {
    lower();
    popLayer();
    releaseFocus();
  };
}
