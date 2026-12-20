import type { TerminalTab } from '../../types/terminal';
import { Modal } from '../common/Modal';
import { WarningIcon } from '../common/icons';

interface TelnetWarningDialogProps {
  tab: TerminalTab;
  hasSavedCredential: boolean;
  hasTemporaryPassword: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}

export function TelnetWarningDialog({
  tab,
  hasSavedCredential,
  hasTemporaryPassword,
  onConfirm,
  onCancel,
}: TelnetWarningDialogProps) {
  const target = `${tab.host}:${tab.port}`;

  return (
    <Modal
      title="Unencrypted Telnet connection"
      onClose={onCancel}
      footer={
        <>
          <button type="button" className="button button--ghost" onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="button button--danger" onClick={onConfirm}>
            Connect over Telnet
          </button>
        </>
      }
    >
      <div className="security-warning" role="alert">
        <WarningIcon size={18} />
        <div>
          <p className="security-warning__title">Telnet sends everything in clear text</p>
          <p className="security-warning__text">
            You are about to connect to <strong>{target}</strong>
            {tab.kind === 'temporary' ? ' using a temporary connection' : ''}. Telnet is
            unencrypted: commands, terminal output and any password you type or send can be read or
            modified by anyone on the network path.
          </p>
        </div>
      </div>

      <ul className="security-warning__list">
        <li>Only connect to devices you trust over a trusted network.</li>
        <li>Do not send sensitive credentials over untrusted networks or the internet.</li>
        {hasSavedCredential ? (
          <li>
            A saved password from your OS credential manager will be sent automatically when a
            password prompt is detected.
          </li>
        ) : null}
        {hasTemporaryPassword ? (
          <li>
            The temporary password you entered will be sent when a password prompt is detected and
            is kept in memory only until this tab closes. It is never saved to SQLite.
          </li>
        ) : null}
        {tab.kind === 'temporary' ? (
          <li>This temporary session is not saved and is discarded when its tab closes.</li>
        ) : null}
      </ul>
    </Modal>
  );
}
