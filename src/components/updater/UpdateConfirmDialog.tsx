import { Modal } from '../common/Modal';
import { WarningIcon } from '../common/icons';

interface UpdateConfirmDialogProps {
  version: string;
  activeSessionCount: number;
  onConfirm: () => void;
  onCancel: () => void;
}

export function UpdateConfirmDialog({
  version,
  activeSessionCount,
  onConfirm,
  onCancel,
}: UpdateConfirmDialogProps) {
  return (
    <Modal
      title="Install update and restart?"
      size="sm"
      onClose={onCancel}
      footer={
        <>
          <button type="button" className="button button--ghost" onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="button button--primary" onClick={onConfirm}>
            Install and Restart
          </button>
        </>
      }
    >
      {activeSessionCount > 0 ? (
        <div className="settings-warning">
          <WarningIcon size={16} />
          <span>
            Installing Kordexa v{version} will close {activeSessionCount} active terminal
            session{activeSessionCount === 1 ? '' : 's'} and restart the application. Any
            unsaved terminal scrollback or running remote commands will be interrupted.
          </span>
        </div>
      ) : (
        <div className="settings-warning">
          <WarningIcon size={16} />
          <span>
            Installing Kordexa v{version} will restart the application. Save any work in
            other windows first.
          </span>
        </div>
      )}
      <p className="form-hint">
        The downloaded package is signature-verified before installation. If verification
        fails, the update is rejected and the current version stays installed.
      </p>
    </Modal>
  );
}
