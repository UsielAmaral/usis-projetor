import { useCallback, useEffect, useRef, useState } from 'react';
import { CircleAlert, Info, Laptop, LoaderCircle, Projector, RefreshCw, Trash2 } from 'lucide-react';
import { getVersion } from '@tauri-apps/api/app';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import './index.css';

import { ManualConnectModal } from './components/ManualConnectModal';
import { KeywordModal } from './components/KeywordModal';
import { AboutModal } from './components/AboutModal';
import { UpdateModal } from './components/UpdateModal';
import { findUpdate } from './update';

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

// computer connected to the projector, as core reports it
interface ProjectorUser {
  name: string;
  ip: string;
  on_screen: boolean;
}

type FailKind = 'capture' | 'not_wayland' | 'rejected' | 'unreachable';

type CastEvent =
  | { id: number; phase: 'joined'; projector: string; me: string; users: ProjectorUser[]; showing: boolean }
  | { id: number; phase: 'show_failed'; kind: FailKind }
  | { id: number; phase: 'sharing' }
  | { id: number; phase: 'connecting'; attempt: number }
  | { id: number; phase: 'casting'; projector: string }
  | { id: number; phase: 'reconnecting'; reason: string };

interface CastEnd {
  id: number;
  error: { kind: FailKind; message: string } | null;
}

// our picture: off, being put up, up, lost and coming back, being taken down
type Show = 'off' | 'starting' | 'on' | 'again' | 'stopping';

type Status =
  | { kind: 'idle' }
  | { kind: 'working'; target: Target; detail: string }
  | { kind: 'joined'; target: Target; me: string; users: ProjectorUser[]; show: Show; failed?: string }
  | { kind: 'stopping' }
  | { kind: 'error'; message: string; target: Target; rejected?: boolean };

const SCAN_EVERY_MS = 12000;

// core speaks english; say it in portuguese by kind
const FAIL_TEXT: Record<FailKind, string> = {
  capture: 'O segundo monitor não foi criado. Tente de novo e, quando o sistema perguntar, clique em Compartilhar.',
  not_wayland:
    'O segundo monitor só funciona em sessão Wayland, e esta é Xorg (X11). Encerre a sessão, clique no seu usuário e, na engrenagem da tela de login, escolha a opção com “Wayland”.',
  rejected: 'O projetor recusou a conexão. Se ele mostrar um código de 4 números, digite o código.',
  unreachable: 'O projetor não respondeu. Veja se ele está ligado e na mesma rede.',
};

const onScreen = (users: ProjectorUser[]) => users.filter((u) => u.on_screen);

// who is on the wall, in one line
function screenText(users: ProjectorUser[], me: string): string {
  const shown = onScreen(users);
  if (shown.length === 0) return 'Ninguém está projetando.';
  if (shown.length > 1) return `${shown.length} computadores estão projetando.`;
  return shown[0].ip === me ? 'Você está projetando.' : `${shown[0].name || shown[0].ip} está projetando.`;
}

// what the button did or will do
function showNote(show: Show, users: ProjectorUser[], me: string): string {
  switch (show) {
    case 'starting':
      return 'Se o sistema perguntar, clique em Compartilhar.';
    case 'on':
      return 'O projetor é o seu segundo monitor. Arraste janelas para ele.';
    case 'again':
      return 'A conexão caiu. Reconectando…';
    case 'stopping':
      return '';
    case 'off': {
      const others = onScreen(users).filter((u) => u.ip !== me);
      return others.length ? `A imagem de ${others.map((u) => u.name || u.ip).join(', ')} vai sair do telão.` : '';
    }
  }
}

// one window: status card + projector list
function App() {
  const [status, setStatus] = useState<Status>({ kind: 'idle' });
  const [found, setFound] = useState<Target[]>([]);
  const [saved, setSaved] = useState<SavedProjector[]>([]);
  const [scanning, setScanning] = useState(false);
  const [sheet, setSheet] = useState<null | 'manual' | 'keyword' | 'about' | 'update'>(null);
  // ip -> some computer is on it
  const [inUse, setInUse] = useState<Record<string, boolean>>({});
  const [version, setVersion] = useState('');
  const [latest, setLatest] = useState<string | null>(null);

  const scanningRef = useRef(false);
  const busyRef = useRef(false);
  const runRef = useRef(0);
  const castIdRef = useRef<number | null>(null);
  const castTargetRef = useRef<Target | null>(null);
  const savedRef = useRef(false);

  const busy = status.kind === 'working' || status.kind === 'joined' || status.kind === 'stopping';
  const closeSheet = useCallback(() => setSheet(null), []);
  useEffect(() => {
    busyRef.current = busy;
  }, [busy]);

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

  // installed version, then compare with the published one. offline: no notice
  useEffect(() => {
    getVersion()
      .then((v) => {
        setVersion(v);
        return findUpdate(v);
      })
      .then(setLatest)
      .catch(console.error);
  }, []);

  // lan discovery, one at a time
  const scan = useCallback(async () => {
    if (scanningRef.current) return;
    scanningRef.current = true;
    setScanning(true);
    let ips: string[] = [];
    try {
      const list = await invoke<Target[]>('discover_projectors');
      setFound(list);
      ips = list.map((p) => p.ip);
    } catch {
      setFound([]);
    }
    try {
      // saved ones too: a projector may answer here and not to discovery
      const known = await invoke<SavedProjector[]>('list_saved_projectors').catch(() => []);
      ips = [...new Set([...ips, ...known.map((p) => p.ip).filter(Boolean)])];
      const states = await Promise.all(ips.map((ip) => invoke<boolean | null>('projector_in_use', { ip }).catch(() => null)));
      // answer that came after we started to connect may be about ourselves: drop it
      if (!busyRef.current) setInUse(Object.fromEntries(ips.map((ip, i) => [ip, states[i] === true])));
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

  // projector job events. ids from an older one get ignored
  useEffect(() => {
    const offEvent = listen<CastEvent>('cast-event', ({ payload: e }) => {
      const t = castTargetRef.current;
      if (e.id !== castIdRef.current || !t) return;
      if (e.phase === 'joined') {
        const name = e.projector || t.name;
        setInUse((m) => ({ ...m, [t.ip]: false }));
        setStatus((s) => {
          const before = s.kind === 'joined' ? s : null;
          // list may change while the monitor is still being made: that is not the end of it
          let show: Show = before?.show ?? 'off';
          if (!e.showing) show = show === 'starting' ? 'starting' : 'off';
          else if (show !== 'off' && show !== 'stopping') show = 'on';
          return { kind: 'joined', target: { ...t, name }, me: e.me, users: e.users, show, failed: before?.failed };
        });
        // once per connection, not on every change of the list
        if (!savedRef.current) {
          savedRef.current = true;
          invoke('save_projector', { name, ssid: '', password: '', ip: t.ip }).catch(() => {}).then(loadSaved);
        }
        return;
      }
      setStatus((s) => {
        // user already asked to stop: late progress does not matter
        if (s.kind !== 'joined' || s.show === 'off' || s.show === 'stopping') return s;
        if (e.phase === 'show_failed') return { ...s, show: 'off', failed: FAIL_TEXT[e.kind] };
        if (e.phase === 'casting') return { ...s, show: 'on' };
        return { ...s, show: e.phase === 'reconnecting' || s.show === 'again' ? 'again' : 'starting' };
      });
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

  // check projector answers, then join it. nothing goes to the screen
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
      savedRef.current = false;
      setStatus({ kind: 'working', target: t, detail: 'Aguarde…' });
      await invoke('join_projector', { castId: id, ip: t.ip, keyword: t.keyword ?? null });
      // cancelled while starting: that stop had nothing to stop yet
      if (stale() && castIdRef.current === null) await invoke('stop_cast');
    } catch (e) {
      console.error(e);
      if (stale()) return;
      castIdRef.current = null;
      castTargetRef.current = null;
      setStatus({ kind: 'error', message: 'Não foi possível conectar. Tente de novo.', target: t });
    }
  }, []);

  // user stop or cancel: forget cast id first so its end event is ignored
  const stop = async () => {
    runRef.current++;
    castIdRef.current = null;
    castTargetRef.current = null;
    setStatus({ kind: 'stopping' });
    await invoke('stop_cast').catch(() => {});
    setStatus({ kind: 'idle' });
  };

  // put this computer on the screen as second monitor, or take it off. connection stays
  const show = (on: boolean) => {
    setStatus((s) => {
      if (s.kind !== 'joined') return s;
      // nothing up yet: no answer to wait for
      return { ...s, show: on ? 'starting' : s.show === 'starting' ? 'off' : 'stopping', failed: undefined };
    });
    invoke('set_showing', { on }).catch(console.error); // not connected any more: cast-end tells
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
        <div className="lm-row-sub">
          {inUse[t.ip] && <span className="lm-in-use">Em uso por outro computador · </span>}
          {sub}
        </div>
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
              {status.kind === 'joined' ? (
                <>
                  <div className="lm-status-head">
                    <span className="lm-live-dot" aria-hidden="true" />
                    <h1 className="lm-status-title">Conectado a {status.target.name}</h1>
                    <button type="button" className="lm-btn destructive" onClick={stop}>
                      Desconectar
                    </button>
                  </div>
                  <p className="lm-status-text">{screenText(status.users, status.me)}</p>
                  {status.failed && (
                    <div className="lm-callout" role="alert">
                      <CircleAlert size={16} />
                      <p>{status.failed}</p>
                    </div>
                  )}
                  <div className="lm-joined">
                    <div>
                      <h2 className="lm-group-head">No telão</h2>
                      <div className={`lm-screen${onScreen(status.users).length ? ' on' : ''}`}>
                        {onScreen(status.users).length ? onScreen(status.users).map((u) => <strong key={u.ip}>{u.name || u.ip}</strong>) : 'Tela livre'}
                      </div>
                      {status.show === 'off' ? (
                        <button type="button" className="lm-btn large primary lm-show" onClick={() => show(true)}>
                          Projetar este computador
                        </button>
                      ) : (
                        <button type="button" className="lm-btn large lm-show" disabled={status.show === 'stopping'} onClick={() => show(false)}>
                          {status.show === 'stopping' ? 'Parando…' : status.show === 'starting' ? 'Cancelar' : 'Parar de projetar'}
                        </button>
                      )}
                      <p className="lm-row-sub lm-show-note">{showNote(status.show, status.users, status.me)}</p>
                    </div>
                    <div>
                      <h2 className="lm-group-head">Computadores conectados ({status.users.length})</h2>
                      <ul className="lm-pcs">
                        {status.users.map((u) => (
                          <li className="lm-row" key={u.ip}>
                            <span className="lm-tile" aria-hidden="true">
                              <Laptop size={17} />
                            </span>
                            <div className="lm-row-text">
                              <div className="lm-row-name">{u.name || u.ip}</div>
                              <div className="lm-row-sub">{u.ip === status.me ? 'Este computador' : u.ip}</div>
                            </div>
                            {u.on_screen && <span className="lm-showing">Projetando</span>}
                          </li>
                        ))}
                      </ul>
                    </div>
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

          {/* connected: only the projector in use matters, and the window fits without scrolling */}
          <section aria-labelledby="lm-projectors" hidden={status.kind === 'joined'}>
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
        </div>
      </main>

      <footer className="lm-footer">
        <span>{version && `Versão ${version}`}</span>
        {latest && (
          <button type="button" className="lm-btn" onClick={() => setSheet('update')}>
            Atualizar para {latest}
          </button>
        )}
        <button type="button" className="lm-icon-btn" onClick={() => setSheet('about')} title="Sobre o aplicativo" aria-label="Sobre o aplicativo">
          <Info size={17} />
        </button>
      </footer>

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
      <AboutModal isOpen={sheet === 'about'} onClose={closeSheet} version={version} />
      <UpdateModal isOpen={sheet === 'update'} onClose={closeSheet} installed={version} latest={latest ?? ''} />
    </div>
  );
}

export default App;
