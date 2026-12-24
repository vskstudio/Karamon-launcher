import { SKIN_MAX_BYTES_ACCEPTED_BY_KARAMON_MOD } from '../../../shared/Karamon';
import { loadSkinImage } from './skinRender';

export interface ImportedSkin {
  image: HTMLImageElement;
  png: string;
  fileName: string;
}

export type SkinFile = { ok: true; skin: ImportedSkin } | { ok: false; error: string };

const NOT_A_PNG: SkinFile = { ok: false, error: 'Ce fichier n’est pas une image PNG.' };

function readAsDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => (typeof reader.result === 'string' ? resolve(reader.result) : reject(new Error('read')));
    reader.onerror = () => reject(reader.error ?? new Error('read'));
    reader.readAsDataURL(file);
  });
}

async function decodePng(file: File): Promise<{ url: string; image: HTMLImageElement } | null> {
  try {
    const url = await readAsDataUrl(file);
    return { url, image: await loadSkinImage(url) };
  } catch {
    return null;
  }
}

export async function readSkinFile(file: File): Promise<SkinFile> {
  if (file.size > SKIN_MAX_BYTES_ACCEPTED_BY_KARAMON_MOD) return { ok: false, error: 'Image trop lourde : 32 Ko au plus.' };
  if (file.type && file.type !== 'image/png') return NOT_A_PNG;
  const decoded = await decodePng(file);
  if (!decoded) return NOT_A_PNG;
  const { url, image } = decoded;
  if (image.naturalWidth !== 64 || (image.naturalHeight !== 64 && image.naturalHeight !== 32)) {
    return { ok: false, error: 'Un skin fait 64 × 64 ou 64 × 32 pixels.' };
  }
  return { ok: true, skin: { image, png: url.slice(url.indexOf(',') + 1), fileName: file.name } };
}
