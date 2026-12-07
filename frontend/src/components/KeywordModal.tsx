import { useEffect, useState } from 'react';
import { Modal } from './Modal';

interface Props {
  isOpen: boolean;
  onClose: () => void;
  onSubmit: (keyword: string) => void;
}

// ask 4-digit projector keyword shown on projector screen
export function KeywordModal({ isOpen, onClose, onSubmit }: Props) {
  const [code, setCode] = useState('');

  useEffect(() => {
    if (!isOpen) setCode('');
  }, [isOpen]);

  const ready = /^\d{4}$/.test(code);

  return (
    <Modal
      isOpen={isOpen}
      onClose={onClose}
      onSubmit={() => ready && onSubmit(code)}
      title="Digitar código"
      text="Digite o código de 4 números que aparece no projetor."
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
        <span className="lm-sr">Código do projetor</span>
        <span className="lm-input code">
          <input
            autoFocus
            inputMode="numeric"
            autoComplete="one-time-code"
            maxLength={4}
            placeholder="••••"
            value={code}
            onChange={(e) => setCode(e.target.value.replace(/\D/g, '').slice(0, 4))}
          />
        </span>
      </label>
    </Modal>
  );
}
