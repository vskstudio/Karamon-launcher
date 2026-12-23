import type { ComponentChildren } from 'preact';
import type { PixelIconName } from '../pixelIcons';
import { PixelIcon } from './PixelIcon';
import './Banner.css';

interface BannerProps {
  pixel: PixelIconName;
  children: ComponentChildren;
  actions?: ComponentChildren;
}

export function Banner({ pixel, children, actions }: BannerProps) {
  return (
    <div class="ui-banner" role="status">
      <PixelIcon name={pixel} size={22} />
      <div class="ui-banner__text">{children}</div>
      {actions ? <div class="ui-banner__actions">{actions}</div> : null}
    </div>
  );
}
