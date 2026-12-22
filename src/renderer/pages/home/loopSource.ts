const H264 = 'video/mp4; codecs="avc1.64002a"';

export function canPlayLoop(video: Pick<HTMLVideoElement, 'canPlayType'> = document.createElement('video')): boolean {
  return video.canPlayType(H264) !== '';
}

export async function loopSource(url: string, protocol: string = location.protocol): Promise<string> {
  if (protocol !== 'tauri:') return url;
  const response = await fetch(url);
  if (!response.ok) throw new Error(`Vidéo d'accueil illisible : ${response.status}`);
  return URL.createObjectURL(await response.blob());
}
