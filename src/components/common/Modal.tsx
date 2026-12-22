import { useEffect, useRef } from 'react';
import type { ReactNode } from 'react';
import { createPortal } from 'react-dom';

import { XIcon } from './icons';

interface ModalProps {
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  size?: 'sm' | 'md' | 'lg';
  /** When false, Escape, backdrop clicks and the close button are disabled. */
  dismissible?: boolean;
}

/**
 * Accessible modal dialog rendered in a portal. Closing via backdrop, Escape or
 * the header button keeps keyboard users from getting trapped.
 */
export function Modal({
  title,
  onClose,
  children,
  footer,
  size = 'sm',
  dismissible = true,
}: ModalProps) {
  const dialogRef = useRef<HTMLDivElement>(null);
  const openedAtRef = useRef<number>(Date.now());

  useEffect(() => {
    const handleKeyDown = (event: globalThis.KeyboardEvent) => {
      if (event.key === 'Escape' && dismissible) {
        event.preventDefault();
        event.stopPropagation();
        onClose();
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [dismissible, onClose]);

  useEffect(() => {
    const focusable = dialogRef.current?.querySelector<HTMLElement>(
      'input, select, textarea, button:not(.modal__close)',
    );
    focusable?.focus({ preventScroll: true });
  }, []);

  return createPortal(
    <div
      className="modal-backdrop"
      onMouseDown={(event) => {
        if (!dismissible || event.target !== event.currentTarget) {
          return;
        }
        // Ignore the trailing click of a double-click that opened this modal.
        if (Date.now() - openedAtRef.current < 300) {
          return;
        }
        onClose();
      }}
    >
      <div
        ref={dialogRef}
        className={`modal modal--${size}`}
        role="dialog"
        aria-modal="true"
        aria-label={title}
      >
        <div className="modal__header">
          <h2 className="modal__title">{title}</h2>
          {dismissible ? (
            <button
              type="button"
              className="icon-button icon-button--sm modal__close"
              onClick={onClose}
              aria-label="Close dialog"
            >
              <XIcon size={16} />
            </button>
          ) : null}
        </div>
        <div className="modal__body">{children}</div>
        {footer ? <div className="modal__footer">{footer}</div> : null}
      </div>
    </div>,
    document.body,
  );
}
