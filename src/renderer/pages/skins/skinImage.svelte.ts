import { loadSkinImage } from './skinRender';

export interface SkinImage {
  readonly image: HTMLImageElement | null;
  readonly loading: boolean;
}

export function followSkinImage(url: () => string | null | undefined): SkinImage {
  let image = $state.raw<HTMLImageElement | null>(null);
  let loading = $state(true);

  $effect(() => {
    const wanted = url();
    let left = false;
    const settle = (loaded: HTMLImageElement | null) => {
      if (left) return;
      image = loaded;
      loading = false;
    };
    loading = wanted !== null;
    if (wanted) {
      void loadSkinImage(wanted).then(settle, () => settle(null));
    } else {
      image = null;
    }
    return () => {
      left = true;
    };
  });

  return {
    get image() {
      return image;
    },
    get loading() {
      return loading;
    },
  };
}
