import { useEffect, useState } from 'react';
import { Modal } from './Modal';
import { downloadUpdate } from '../update';

interface Props {
  isOpen: boolean;
  onClose: () => void;
  installed: string;
  latest: string;
}

// installed vs published version; the browser downloads the installer
export function UpdateModal({ isOpen, onClose, installed, latest }: Props) {
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    if (!isOpen) setFailed(false);
  }, [isOpen]);

  const download = async () => {
    try {
      await downloadUpdate();
      onClose();
    } catch (e) {
      console.error(e);
      setFailed(true);
    }
  };

  return (
    <Modal
      isOpen={isOpen}
      onClose={onClose}
      onSubmit={download}
      title="Atualização disponível"
      text={`Versão instalada: ${installed}. Versão nova: ${latest}.`}
      footer={
        <>
          <button type="button" className="lm-btn" onClick={onClose}>
            Agora não
          </button>
          <button type="submit" className="lm-btn primary">
            Baixar
          </button>
        </>
      }
    >
      <p className="lm-sheet-text">O navegador vai baixar o instalador. Feche o USIS Projetor, abra o arquivo baixado e instale.</p>
      {failed && (
        <p className="lm-field-error" role="alert">
          Não foi possível abrir o navegador.
        </p>
      )}
    </Modal>
  );
}
