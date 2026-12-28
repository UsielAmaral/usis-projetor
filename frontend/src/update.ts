import { getBundleType } from '@tauri-apps/api/app';
import { openUrl } from '@tauri-apps/plugin-opener';

export const PROJECT_URL = 'https://github.com/UsielAmaral/usis-projetor';
const LATEST_API = 'https://api.github.com/repos/UsielAmaral/usis-projetor/releases/latest';

// true when a is a later version than b. numbers, not text: 0.3.10 > 0.3.9
function isNewer(a: string, b: string): boolean {
  const x = a.split('.').map(Number);
  const y = b.split('.').map(Number);
  for (let i = 0; i < 3; i++) {
    if (x[i] !== y[i]) return x[i] > y[i];
  }
  return false;
}

// published version when later than the installed one, else null
export async function findUpdate(installed: string): Promise<string | null> {
  const res = await fetch(LATEST_API, { signal: AbortSignal.timeout(10000) });
  if (!res.ok) return null;
  const { tag_name } = (await res.json()) as { tag_name?: string };
  const latest = /^v(\d+\.\d+\.\d+)$/.exec(tag_name ?? '')?.[1];
  return latest && isNewer(latest, installed) ? latest : null;
}

// same package kind as installed; unknown kind goes to the release page
export async function downloadUpdate(): Promise<void> {
  const kind: string | null = await getBundleType().catch(() => null);
  const file = kind === 'deb' ? 'usis-projetor_amd64.deb' : kind === 'appimage' ? 'usis-projetor_x86_64.AppImage' : null;
  await openUrl(`${PROJECT_URL}/releases/latest${file ? `/download/${file}` : ''}`);
}
