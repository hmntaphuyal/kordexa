import { useEffect, useRef, useState } from 'react';
import type { KeyboardEvent as ReactKeyboardEvent } from 'react';

import type { ISearchOptions } from '@xterm/addon-search';

import { terminalSearch } from '../../services/backend';
import { readSearchDecorations } from '../../terminal/terminalTheme';
import type { TerminalHandle } from '../../types/terminal';
import type { Theme } from '../../types/theme';
import { ArrowDownIcon, ArrowUpIcon, SearchIcon, XIcon } from '../common/icons';

interface TerminalSearchProps {
  terminal: TerminalHandle | null;
  connectionId: string | null;
  theme: Theme;
  open: boolean;
  onClose: () => void;
}

interface MatchState {
  count: number;
  index: number;
}

const NO_MATCHES: MatchState = { count: 0, index: -1 };

function buildSearchOptions(incremental: boolean): ISearchOptions {
  return {
    caseSensitive: false,
    regex: false,
    wholeWord: false,
    incremental,
    decorations: readSearchDecorations(),
  };
}

/**
 * Overlay find bar for the active terminal. It performs arbitrary text
 * searches against the active xterm.js buffer using SearchAddon, with
 * case-insensitive matching, highlighted matches, count and navigation.
 * Opened with Ctrl/Cmd+F and dismissed with Escape.
 */
export function TerminalSearch({
  terminal,
  connectionId,
  theme,
  open,
  onClose,
}: TerminalSearchProps) {
  const [query, setQuery] = useState('');
  const [matches, setMatches] = useState<MatchState>(NO_MATCHES);
  const [historyMatches, setHistoryMatches] = useState<{
    total: number;
    truncated: boolean;
    scannedBytes: number;
  } | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!open) {
      return;
    }
    const frame = requestAnimationFrame(() => {
      inputRef.current?.focus({ preventScroll: true });
      inputRef.current?.select();
    });
    return () => cancelAnimationFrame(frame);
  }, [open]);

  useEffect(() => {
    if (!terminal) {
      setMatches(NO_MATCHES);
      return;
    }

    const subscription = terminal.search.onDidChangeResults((event) => {
      setMatches({ count: event.resultCount, index: event.resultIndex });
    });

    return () => subscription.dispose();
  }, [terminal]);

  // Also query the bounded native captured-output buffer. This complements
  // xterm's rendered-buffer search without receiving or modifying the stream.
  useEffect(() => {
    if (!open || query.length === 0 || !connectionId) {
      setHistoryMatches(null);
      return;
    }
    let cancelled = false;
    const timer = window.setTimeout(() => {
      void terminalSearch(connectionId, query, false, 100)
        .then((result) => {
          if (!cancelled) {
            setHistoryMatches({
              total: result.totalMatches,
              truncated: result.truncated,
              scannedBytes: result.scannedBytes,
            });
          }
        })
        .catch(() => {
          if (!cancelled) {
            setHistoryMatches(null);
          }
        });
    }, 150);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [connectionId, open, query]);

  useEffect(() => {
    if (!open || !terminal) {
      return;
    }

    if (query.length === 0) {
      terminal.search.clearDecorations();
      terminal.search.clearActiveDecoration();
      setMatches(NO_MATCHES);
      return;
    }

    terminal.search.clearDecorations();
    const found = terminal.search.findNext(query, buildSearchOptions(true));
    if (!found) {
      setMatches(NO_MATCHES);
    }
  }, [terminal, query, theme, open]);

  const clearDecorations = () => {
    if (terminal) {
      terminal.search.clearDecorations();
      terminal.search.clearActiveDecoration();
    }
    setMatches(NO_MATCHES);
  };

  const close = () => {
    clearDecorations();
    onClose();
  };

  const runFind = (direction: 'next' | 'previous') => {
    if (!terminal || query.length === 0) {
      return;
    }

    const options = buildSearchOptions(false);
    const found =
      direction === 'next'
        ? terminal.search.findNext(query, options)
        : terminal.search.findPrevious(query, options);

    if (!found) {
      setMatches(NO_MATCHES);
    }
  };

  const handleKeyDown = (event: ReactKeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'Enter') {
      event.preventDefault();
      runFind(event.shiftKey ? 'previous' : 'next');
    } else if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      if (query.length > 0) {
        setQuery('');
        clearDecorations();
      } else {
        close();
      }
    }
  };

  if (!open) {
    return null;
  }

  const countLabel = (() => {
    if (!terminal) {
      return 'No terminal';
    }
    if (query.length === 0) {
      return '0 / 0';
    }
    if (matches.count === 0) {
      return 'No matches';
    }
    if (matches.index < 0) {
      return `${matches.count} matches`;
    }
    return `${matches.index + 1} / ${matches.count}`;
  })();

  return (
    <div className="terminal-find" role="search" aria-label="Find in terminal">
      <div className="terminal-find__field">
        <SearchIcon size={15} className="terminal-find__icon" />
        <input
          ref={inputRef}
          type="text"
          className="terminal-find__input"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          onKeyDown={handleKeyDown}
          placeholder="Find in terminal…"
          aria-label="Find in terminal"
          disabled={!terminal}
          spellCheck={false}
          autoComplete="off"
        />
        {query.length > 0 && historyMatches && historyMatches.total > 0 ? (
          <span
            className="terminal-find__history"
            title={`${historyMatches.total}${historyMatches.truncated ? '+' : ''} match(es) in the bounded native captured output (${historyMatches.scannedBytes} bytes scanned)`}
          >
            {historyMatches.total}
            {historyMatches.truncated ? '+' : ''} captured
          </span>
        ) : null}
        <span
          className={`terminal-find__count${
            query.length > 0 && matches.count === 0 ? ' terminal-find__count--empty' : ''
          }`}
          aria-live="polite"
        >
          {countLabel}
        </span>
        <button
          type="button"
          className="icon-button icon-button--sm"
          onClick={() => runFind('previous')}
          disabled={!terminal || query.length === 0}
          aria-label="Previous match (Shift+Enter)"
          title="Previous match (Shift+Enter)"
        >
          <ArrowUpIcon size={15} />
        </button>
        <button
          type="button"
          className="icon-button icon-button--sm"
          onClick={() => runFind('next')}
          disabled={!terminal || query.length === 0}
          aria-label="Next match (Enter)"
          title="Next match (Enter)"
        >
          <ArrowDownIcon size={15} />
        </button>
        <button
          type="button"
          className="icon-button icon-button--sm"
          onClick={close}
          aria-label="Close find bar"
          title="Close (Escape)"
        >
          <XIcon size={15} />
        </button>
      </div>
    </div>
  );
}
