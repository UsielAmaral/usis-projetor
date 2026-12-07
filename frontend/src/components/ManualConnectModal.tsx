import { useEffect, useState } from 'react';
import { Modal } from './Modal';

interface Props {
  isOpen: boolean;
  onClose: () => void;
  onConnect: (ip: string) => void;
}

const isIpv4 = (s: string) => /^(0|[1-9]\d{0,2})(\.(0|[1-9]\d{0,2})){3}$/.test(s) && s.split('.').every((n) => Number(n) <= 255);

// not found by discovery: type ip shown on projector screen
export function ManualConnectModal({ isOpen, onClose, onConnect }: Props) {
  const [ip, setIp] = useState('');

  useEffect(() => {
    if (!isOpen) setIp('');
  }, [isOpen]);

  const value = ip.trim();
  const ready = isIpv4(value);

  return (
    <Modal
      isOpen={isOpen}
      onClose={onClose}
      onSubmit={() => ready && onConnect(value)}
      title="Digitar IP do projetor"
      text="O IP aparece na tela de rede do projetor."
      footer={
        <>
          <button type="button" className="lm-btn" onClick={onClose}>
            Cancelar
          </button>
          <button type="submit" className="lm-btn primary" disabled={!ready}>
            Conectar
          </button>
        </>
      }
    >
      <label className="lm-field">
        <span className="lm-field-label">IP</span>
        <span className="lm-input">
          <input autoFocus spellCheck={false} placeholder="192.168.88.50" value={ip} onChange={(e) => setIp(e.target.value)} />
        </span>
      </label>
    </Modal>
  );
}
