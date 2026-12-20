import { Modal } from './Modal';
import { InfoIcon } from './icons';

interface AboutDialogProps {
  version: string;
  onClose: () => void;
}

export function AboutDialog({ version, onClose }: AboutDialogProps) {
  return (
    <Modal
      title="About Kordexa"
      size="sm"
      onClose={onClose}
      footer={
        <button type="button" className="button button--primary" onClick={onClose}>
          Close
        </button>
      }
    >
      <div className="about-dialog">
        <div className="about-dialog__hero">
          <img
            className="about-dialog__icon"
            src={`${import.meta.env.BASE_URL}assets/branding/kordexa-icon.svg`}
            alt="Kordexa"
            width={36}
            height={36}
            draggable={false}
          />
          <div>
            <h3 className="about-dialog__name">Kordexa</h3>
            <div className="about-dialog__version">Version {version}</div>
          </div>
        </div>

        <dl className="about-dialog__meta">
          <dt>Developer</dt>
          <dd>Hemanta Phuyal</dd>
          <dt>Description</dt>
          <dd>
            Open-source, cross-platform terminal emulator and network management application for
            ISPs, NOC teams, OLT engineers, and infrastructure administrators.
          </dd>
          <dt>License</dt>
          <dd>Apache License 2.0</dd>
          <dt>Stack</dt>
          <dd>Rust · Tauri 2 · React · TypeScript · xterm.js · SQLite · OS Keyring</dd>
          <dt>Repository</dt>
          <dd>
            <a
              href="https://github.com/hmntaphuyal/kordexa"
              target="_blank"
              rel="noreferrer"
              className="about-dialog__link"
            >
              github.com/hmntaphuyal/kordexa
            </a>
          </dd>
        </dl>

        <p className="form-note">
          <InfoIcon size={16} />
          <span>
            Passwords, TACACS Send Strings, and Sync group secrets are stored only in your OS
            keyring and are never written in plaintext to SQLite or logs.
          </span>
        </p>
      </div>
    </Modal>
  );
}
