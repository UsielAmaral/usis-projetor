import { Modal } from './Modal';

// computer already on projector, as core reports it
export interface OtherUser {
  name: string;
  ip: string;
  on_screen: boolean;
}

interface Props {
  isOpen: boolean;
  onClose: () => void;
  onConfirm: () => void;
  users: OtherUser[];
}

// somebody else is on the projector: say who, let user decide.
// no primary button on purpose: sheet then focuses Cancelar, so a stray enter does not take the screen
export function InUseModal({ isOpen, onClose, onConfirm, users }: Props) {
  return (
    <Modal
      isOpen={isOpen}
      onClose={onClose}
      onSubmit={onConfirm}
      title="O projetor está em uso"
      text="Se você conectar, a sua tela pode tirar do projetor a imagem de quem está transmitindo."
      footer={
        <>
          <button type="button" className="lm-btn" onClick={onClose}>
            Cancelar
          </button>
          <button type="submit" className="lm-btn destructive">
            Conectar mesmo assim
          </button>
        </>
      }
    >
      {users.length > 0 ? (
        <ul className="lm-users">
          {users.map((u) => (
            <li key={u.ip}>
              <strong>{u.name || u.ip}</strong>
              <span>{u.on_screen ? 'Transmitindo agora' : 'Só conectado'}</span>
            </li>
          ))}
        </ul>
      ) : (
        <p className="lm-row-sub">Não foi possível saber quem está conectado.</p>
      )}
    </Modal>
  );
}
