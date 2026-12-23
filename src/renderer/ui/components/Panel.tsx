import type { ComponentChildren } from 'preact';
import { useId } from 'preact/hooks';
import { cx } from '../cx';
import './Panel.css';

interface PanelProps {
  children?: ComponentChildren;
  padding?: 'md' | 'lg';
  title?: ComponentChildren;
  actions?: ComponentChildren;
  class?: string;
}

export function Panel({ children, padding = 'md', title, actions, class: className }: PanelProps) {
  const titleId = useId();
  return (
    <section class={cx('ui-panel', 'surface', `ui-panel--pad-${padding}`, className)} aria-labelledby={title ? titleId : undefined}>
      {title || actions ? (
        <header class="ui-panel__head">
          {title ? (
            <h2 id={titleId} class="ui-panel__title">
              {title}
            </h2>
          ) : (
            <span />
          )}
          {actions ? <div class="ui-panel__actions">{actions}</div> : null}
        </header>
      ) : null}
      {children}
    </section>
  );
}

interface PanelButtonProps {
  children?: ComponentChildren;
  onClick: () => void;
  label?: string;
  describedBy?: string;
  class?: string;
}

export function PanelButton({ children, onClick, label, describedBy, class: className }: PanelButtonProps) {
  return (
    <button
      type="button"
      class={cx('ui-panel', 'ui-panel--button', 'surface', 'ui-panel--pad-md', className)}
      aria-label={label}
      aria-describedby={describedBy}
      onClick={onClick}
    >
      {children}
    </button>
  );
}
