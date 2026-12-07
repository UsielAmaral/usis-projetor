import { useCallback, useEffect, useRef, useState } from 'react';
import { CircleAlert, LoaderCircle, Projector, RefreshCw, Trash2 } from 'lucide-react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import './index.css';

import { ManualConnectModal } from './components/ManualConnectModal';
import { KeywordModal } from './components/KeywordModal';

// projector to connect to
interface Target {
  name: string;
  ip: string;
  keyword?: string;
}

interface SavedProjector {
  name: string;
  ssid: string;
  ip: string;
}

type FailKind = 'capture' | 'rejected' | 'unreachable';

type CastEvent =
  | { id: number; phase: 'sharing' }
  | { id: number; phase: 'connecting'; attempt: number }
  | { id: number; phase: 'casting'; projector: string }
  | { id: number; phase: 'reconnecting'; reason: string };

interface CastEnd {
  id: number;
  error: { kind: FailKind; message: string } | null;
}

type Status =
  | { kind: 'idle' }
  | { kind: 'working'; target: Target; detail: string }
  | { kind: 'casting'; target: Target }
  | { kind: 'stopping' }
  | { kind: 'error'; message: string; target: Target; rejected?: boolean };

const FULL_HD_KEY = 'usis-projetor-full-hd';
const SCAN_EVERY_MS = 12000;

// core speaks english; say it in portuguese by kind
const FAIL_TEXT: Record<FailKind, string> = {
  capture: 'O segundo monitor não foi criado. Tente de novo e, quando o sistema perguntar, clique em Compartilhar.',
  rejected: 'O projetor recusou a conexão. Se ele mostrar um código de 4 números, digite o código.',
  unreachable: 'O projetor não respondeu. Veja se ele está ligado e na mesma rede.',
};

function phaseText(e: CastEvent): string {
  switch (e.phase) {
    case 'sharing':
      return 'Se o sistema perguntar, clique em Compartilhar.';
    case 'reconnecting':
      return 'A conexão caiu. Reconectando…';
    default:
      return 'Aguarde…';
  }
}

// one window: status card + projector list
function App() {
  const [status, setStatus] = useState<Status>({ kind: 'idle' });
  const [found, setFound] = useState<Target[]>([]);
  const [saved, setSaved] = useState<SavedProjector[]>([]);
  const [scanning, setScanning] = useState(false);
  const [fullHd, setFullHd] = useState(() => localStorage.getItem(FULL_HD_KEY) === '1');
  const [sheet, setSheet] = useState<null | 'manual' | 'keyword'>(null);

  const scanningRef = useRef(false);
  const runRef = useRef(0);
  const castIdRef = useRef<number | null>(null);
  const castTargetRef = useRef<Target | null>(null);

  const busy = status.kind === 'working' || status.kind === 'casting' || status.kind === 'stopping';
  const closeSheet = useCallback(() => setSheet(null), []);

  const loadSaved = useCallback(async () => {
    try {
      setSaved(await invoke<SavedProjector[]>('list_saved_projectors'));
    } catch {
      /* no store yet */
    }
  }, []);

  useEffect(() => {
    loadSaved();
  }, [loadSaved]);

  // lan discovery, one at a time
  const scan = useCallback(async () => {
    if (scanningRef.current) return;
    scanningRef.current = true;
    setScanning(true);
    try {
      setFound(await invoke<Target[]>('discover_projectors'));
    } catch {
      setFound([]);
    } finally {
      scanningRef.current = false;
      setScanning(false);
    }
  }, []);

  // rescan on a timer, paused while connecting or casting
  useEffect(() => {
    if (busy) return;
    scan();
    const id = window.setInterval(scan, SCAN_EVERY_MS);
    return () => window.clearInterval(id);
  }, [busy, scan]);

  // cast thread events. ids from an older cast get ignored
  useEffect(() => {
    const offEvent = listen<CastEvent>('cast-event', ({ payload }) => {
      const t = castTargetRef.current;
      if (payload.id !== castIdRef.current || !t) return;
      if (payload.phase === 'casting') {
        const name = payload.projector || t.name;
        setStatus({ kind: 'casting', target: { ...t, name } });
        // remember projector once it really works
        invoke('save_projector', { name, ssid: '', password: '', ip: t.ip }).catch(() => {}).then(loadSaved);
      } else {
        setStatus({ kind: 'working', target: t, detail: phaseText(payload) });
      }
    });
    const offEnd = listen<CastEnd>('cast-end', ({ payload }) => {
      const t = castTargetRef.current;
      if (payload.id !== castIdRef.current || !t) return;
      castIdRef.current = null;
      castTargetRef.current = null;
      const { error } = payload;
      if (error) {
        console.error(error.message);
        setStatus({ kind: 'error', message: FAIL_TEXT[error.kind], target: t, rejected: error.kind === 'rejected' });
      } else {
        setStatus({ kind: 'idle' });
      }
    });
    return () => {
      offEvent.then((f) => f());
      offEnd.then((f) => f());
    };
  }, [loadSaved]);

  // check projector answers, then start cast as second monitor
  const connect = useCallback(async (t: Target) => {
    const run = ++runRef.current;
    const stale = () => runRef.current !== run;
    setStatus({ kind: 'working', target: t, detail: 'Procurando o projetor…' });
    try {
      const reachable = await invoke<boolean>('probe_projector', { ip: t.ip });
      if (stale()) return;
      if (!reachable) {
        setStatus({ kind: 'error', message: FAIL_TEXT.unreachable, target: t });
        return;
      }
      const id = (Date.now() % 1e9) + run;
      castIdRef.current = id;
      castTargetRef.current = t;
      await invoke('start_cast', { castId: id, ssid: '', password: '', ip: t.ip, keyword: t.keyword ?? null, extend: true, fullHd });
      // cancelled while starting: that stop had nothing to stop yet
      if (stale() && castIdRef.current === null) await invoke('stop_cast');
    } catch (e) {
      console.error(e);
      if (stale()) return;
      castIdRef.current = null;
      castTargetRef.current = null;
      setStatus({ kind: 'error', message: 'Não foi possível conectar. Tente de novo.', target: t });
    }
  }, [fullHd]);

  // user stop or cancel: forget cast id first so its end event is ignored
  const stop = async () => {
    runRef.current++;
    castIdRef.current = null;
    castTargetRef.current = null;
    setStatus({ kind: 'stopping' });
    await invoke('stop_cast').catch(() => {});
    setStatus({ kind: 'idle' });
  };

  const toggleFullHd = () => {
    localStorage.setItem(FULL_HD_KEY, fullHd ? '0' : '1');
    setFullHd(!fullHd);
  };

  const forget = async (name: string) => {
    const p = saved.find((s) => s.name === name);
    if (p) await invoke('forget_projector', { key: p.ssid || p.name }).catch(() => {});
    loadSaved();
  };

  // found now first; saved ones that did not answer after. dhcp may change ip, so match by name too
  const offline = saved.filter((s) => s.ip && !found.some((f) => f.ip === s.ip || f.name === s.name));

  const renderRow = (t: Target, sub: string, forgettable: boolean) => (
    <div className="lm-row" key={`${t.name}-${t.ip}`}>
      <span className="lm-tile projector" aria-hidden="true">
        <Projector size={17} />
      </span>
      <div className="lm-row-text">
        <div className="lm-row-name">{t.name}</div>
        <div className="lm-row-sub">{sub}</div>
      </div>
      {forgettable && (
        <button type="button" className="lm-icon-btn" disabled={busy} onClick={() => forget(t.name)} title="Esquecer" aria-label={`Esquecer ${t.name}`}>
          <Trash2 size={15} />
        </button>
      )}
      <button type="button" className="lm-btn primary" disabled={busy} onClick={() => connect(t)} aria-label={`Conectar a ${t.name}`}>
        Conectar
      </button>
    </div>
  );

  return (
    <div className="lm-app">
      <main className="lm-main">
        <div className="lm-column">
          {status.kind !== 'idle' && (
            <section className="lm-status" aria-live="polite">
              {status.kind === 'casting' ? (
                <>
                  <div className="lm-status-head">
                    <span className="lm-live-dot" aria-hidden="true" />
                    <h1 className="lm-status-title">Conectado a {status.target.name}</h1>
                  </div>
                  <p className="lm-status-text">O projetor é o seu segundo monitor. Arraste janelas para ele.</p>
                  <div className="lm-actions">
                    <button type="button" className="lm-btn large destructive" onClick={stop}>
                      Desconectar
                    </button>
                  </div>
                </>
              ) : status.kind === 'working' ? (
                <>
                  <div className="lm-status-head">
                    <LoaderCircle size={20} className="lm-spin" aria-hidden="true" />
                    <h1 className="lm-status-title">Conectando a {status.target.name}</h1>
                  </div>
                  <p className="lm-status-text">{status.detail}</p>
                  <div className="lm-actions">
                    <button type="button" className="lm-btn large" onClick={stop}>
                      Cancelar
                    </button>
                  </div>
                </>
              ) : status.kind === 'stopping' ? (
                <div className="lm-status-head">
                  <LoaderCircle size={20} className="lm-spin" aria-hidden="true" />
                  <h1 className="lm-status-title">Desconectando…</h1>
                </div>
              ) : (
                <>
                  <div className="lm-callout" role="alert">
                    <CircleAlert size={16} />
                    <p>{status.message}</p>
                  </div>
                  <div className="lm-actions">
                    {status.rejected && (
                      <button type="button" className="lm-btn large primary" onClick={() => setSheet('keyword')}>
                        Digitar código
                      </button>
                    )}
                    <button type="button" className="lm-btn large" onClick={() => connect(status.target)}>
                      Tentar de novo
                    </button>
                  </div>
                </>
              )}
            </section>
          )}

          <section aria-labelledby="lm-projectors">
            <h2 className="lm-group-head" id="lm-projectors">
              Projetores
              <button type="button" className="lm-icon-btn" onClick={scan} disabled={busy || scanning} title="Procurar de novo" aria-label="Procurar de novo">
                <RefreshCw size={15} className={scanning ? 'lm-spin' : ''} />
              </button>
            </h2>
            <div className="lm-group">
              {found.map((f) => renderRow(f, f.ip, false))}
              {offline.map((s) => renderRow({ name: s.name, ip: s.ip }, `Usado antes · ${s.ip}`, true))}
              {found.length + offline.length === 0 && (
                <p className="lm-empty">{scanning ? 'Procurando…' : 'Nenhum projetor encontrado nesta rede.'}</p>
              )}
            </div>
            <div className="lm-actions">
              <button type="button" className="lm-btn" disabled={busy} onClick={() => setSheet('manual')}>
                Digitar IP…
              </button>
            </div>
          </section>

          <div className="lm-setting">
            <div>
              <strong>Full HD (experimental)</strong>
              <span>Imagem mais nítida. Se o telão ficar vazio, desconecte e desligue.</span>
            </div>
            <button
              type="button"
              className="lm-switch"
              role="switch"
              aria-checked={fullHd}
              aria-label="Full HD (experimental)"
              disabled={busy}
              onClick={toggleFullHd}
            />
          </div>
        </div>
      </main>

      <ManualConnectModal
        isOpen={sheet === 'manual'}
        onClose={closeSheet}
        onConnect={(ip) => {
          closeSheet();
          connect({ name: ip, ip });
        }}
      />
      <KeywordModal
        isOpen={sheet === 'keyword'}
        onClose={closeSheet}
        onSubmit={(keyword) => {
          closeSheet();
          if (status.kind === 'error') connect({ ...status.target, keyword });
        }}
      />
    </div>
  );
}

export default App;
