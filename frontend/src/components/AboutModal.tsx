import { openUrl } from '@tauri-apps/plugin-opener';
import { Modal } from './Modal';
import { PROJECT_URL } from '../update';

interface Props {
  isOpen: boolean;
  onClose: () => void;
  version: string;
}

// what the app does, how to use it, limits and credits
export function AboutModal({ isOpen, onClose, version }: Props) {
  return (
    <Modal
      isOpen={isOpen}
      onClose={onClose}
      onSubmit={onClose}
      wide
      title="Sobre o USIS Projetor"
      text={`Versão ${version}`}
      footer={
        <>
          <button type="button" className="lm-btn" onClick={() => openUrl(PROJECT_URL).catch(console.error)}>
            Página do projeto
          </button>
          <button type="submit" className="lm-btn primary">
            Fechar
          </button>
        </>
      }
    >
      <div className="lm-about">
        <p>Usa um projetor Epson em rede como segundo monitor, sem cabo HDMI. Sua tela principal nunca é projetada.</p>
        <ol className="lm-steps">
          <li>
            <p>Ligue o projetor na mesma rede do computador.</p>
          </li>
          <li>
            <p>
              Clique em <strong>Conectar</strong>. Se o sistema perguntar, clique em <strong>Compartilhar</strong>.
            </p>
          </li>
          <li>
            <p>Arraste para o novo monitor o que quiser projetar.</p>
          </li>
          <li>
            <p>
              Para terminar, clique em <strong>Desconectar</strong>.
            </p>
          </li>
        </ol>
        <p>O som não é transmitido: ele continua saindo no computador.</p>
        <p className="lm-about-legal">
          Projeto independente, sem vínculo, patrocínio ou aprovação da Epson. Baseado no LibreMP, de Muaz Ismail Mohammed. Licença MIT.
        </p>
      </div>
    </Modal>
  );
}
