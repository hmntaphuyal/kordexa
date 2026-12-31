import type { IDecoration, IMarker, Terminal } from '@xterm/xterm';

import type { SemanticColors } from './terminalTheme';

/** Upper bound on decorations created for one viewport refresh. */
export const MAX_SEMANTIC_DECORATIONS = 600;

type SemanticKind = keyof SemanticColors;

interface SemanticRule {
  kind: SemanticKind;
  pattern: RegExp;
}

/**
 * Network-oriented semantic vocabulary. Patterns are deliberately byte/line
 * local and only inspect the rendered text buffer; they never modify terminal
 * bytes, add ANSI escapes, or inject anything into the remote device stream.
 */
const RULES: SemanticRule[] = [
  {
    kind: 'interface',
    pattern:
      /\b(?:GigabitEthernet|TenGigabitEthernet|FastEthernet|Port-channel|Ethernet|Loopback|Tunnel|Serial|Vlan|gpon-onu_|gpon-olt_|xe-|ge-)[A-Za-z0-9:./_-]*\b/g,
  },
  {
    kind: 'interface',
    pattern: /\b(?:Gi|Te|Fa|Eth|GE|XGE)\d[A-Za-z0-9:./_-]*\b/g,
  },
  {
    kind: 'mac',
    pattern: /\b(?:[0-9A-Fa-f]{2}[:-]){5}[0-9A-Fa-f]{2}\b/g,
  },
  {
    kind: 'mac',
    pattern: /\b(?:[0-9A-Fa-f]{4}\.){2}[0-9A-Fa-f]{4}\b/g,
  },
  {
    kind: 'address',
    pattern:
      /\b(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)(?:\/\d{1,2})?\b/g,
  },
  {
    kind: 'speed',
    pattern: /\b\d+(?:\.\d+)?\s?(?:bps|Kbps|Mbps|Gbps|Tbps)\b/g,
  },
  {
    kind: 'protocol',
    pattern:
      /\b(?:TCP|UDP|ICMPv?6?|SSH|Telnet|SNMP|HTTPS?|OSPFv?3?|BGP|EIGRP|RIP|STP|RSTP|VLAN|LLDP|CDP|DHCP|NTP|TACACS\+?|DNS|ARP|MPLS|QoS|BFD|LACP)\b/g,
  },
  {
    kind: 'up',
    pattern:
      /\b(?:UP|up|Up|connected|Connected|CONNECTED|online|Online|ONLINE|active|Active|ACTIVE|enabled|Enabled|ENABLED|established|Established|ESTABLISHED)\b/g,
  },
  {
    kind: 'down',
    pattern:
      /\b(?:DOWN|down|Down|administratively down|Administratively down|notconnect|disabled|Disabled|DISABLED|offline|Offline|OFFLINE|inactive|Inactive|INACTIVE|err-disabled|shutdown|Shutdown|SHUTDOWN|unreachable|Unreachable)\b/g,
  },
  {
    kind: 'warning',
    pattern:
      /\b(?:WARNING|Warning|warning|WARN|warn|degraded|Degraded|flapping|Flapping|half|Half|dying[\s-]gasp|Dying[\s-]gasp|DYING[\s-]GASP|pending|Pending|retrying|Retrying)\b/g,
  },
  {
    kind: 'error',
    pattern:
      /\b(?:ERROR|Error|error|FAILED|Failed|failed|FAIL|fail|failure|Failure|denied|Denied|refused|Refused|timeout|Timeout|timed out|Timed out|critical|Critical|CRITICAL|alert|Alert|ALERT|emergency|Emergency|LOSi?|LOFi?|LOS|LOF|fault|Fault|FAULT|alarm|Alarm|ALARM|power[\s-]fail|Power[\s-]fail)\b/g,
  },
  {
    kind: 'up',
    pattern: /-(?:1[0-9]|2[0-4])(?:\.\d+)?\s?dBm\b/gi,
  },
  {
    kind: 'warning',
    pattern: /-2[5-7](?:\.\d+)?\s?dBm\b/gi,
  },
  {
    kind: 'error',
    pattern: /-(?:2[8-9]|3[0-9]|4[0-9])(?:\.\d+)?\s?dBm\b/gi,
  },
];

interface Decorations {
  markers: IMarker[];
  decorations: IDecoration[];
}

export interface SemanticHighlightController {
  refresh: () => void;
  dispose: () => void;
}

/**
 * Applies visual-only semantic highlighting to visible xterm buffer rows using
 * the xterm decoration API (proposed API). Decorations are anchored to buffer
 * markers, bounded to the visible viewport and capped per refresh so sustained
 * output cannot grow memory or slow scrolling. Remote bytes and xterm's buffer
 * text remain untouched, including copy/selection and device input.
 */
export function attachSemanticHighlighting(
  terminal: Terminal,
  getColors: () => SemanticColors,
  isEnabled: () => boolean,
): SemanticHighlightController {
  let disposed = false;
  let frame = 0;
  let current: Decorations = { markers: [], decorations: [] };
  let colors = getColors();

  const clear = () => {
    for (const decoration of current.decorations) {
      try {
        decoration.dispose();
      } catch {
        // Decorations can already be disposed by xterm when their line is trimmed.
      }
    }
    for (const marker of current.markers) {
      try {
        marker.dispose();
      } catch {
        // Marker disposal is idempotent; ignore already-disposed markers.
      }
    }
    current = { markers: [], decorations: [] };
  };

  const refreshNow = () => {
    frame = 0;
    clear();
    if (disposed || !isEnabled()) {
      return;
    }
    const buffer = terminal.buffer.active;
    if (buffer.type !== 'normal') {
      return;
    }
    colors = getColors();
    const anchorLine = buffer.baseY + buffer.cursorY;
    const firstRow = Math.max(0, buffer.viewportY);
    const lastRow = Math.min(buffer.length - 1, buffer.viewportY + terminal.rows - 1);
    let created = 0;

    for (let row = firstRow; row <= lastRow && created < MAX_SEMANTIC_DECORATIONS; row += 1) {
      const line = buffer.getLine(row);
      if (!line) {
        continue;
      }
      // Build the visible text and a UTF-16 index -> cell column map together
      // so wide or combining characters cannot shift decoration positions.
      let text = '';
      const columns: number[] = [];
      for (let col = 0; col < terminal.cols; col += 1) {
        const cell = line.getCell(col);
        if (!cell) {
          break;
        }
        const chars = cell.getChars();
        for (let index = 0; index < chars.length; index += 1) {
          text += chars[index];
          columns.push(col);
        }
      }
      // Trim trailing blank cells from the working text.
      let effectiveLength = text.length;
      while (effectiveLength > 0 && text[effectiveLength - 1] === ' ') {
        effectiveLength -= 1;
      }
      text = text.slice(0, effectiveLength);
      if (effectiveLength === 0 || columns.length < effectiveLength) {
        continue;
      }
      const occupied = new Uint8Array(effectiveLength);
      let marker: IMarker | null = null;

      for (const rule of RULES) {
        if (created >= MAX_SEMANTIC_DECORATIONS) {
          break;
        }
        rule.pattern.lastIndex = 0;
        let match: RegExpExecArray | null;
        while ((match = rule.pattern.exec(text)) !== null) {
          if (match[0].length === 0) {
            rule.pattern.lastIndex += 1;
            continue;
          }
          const startIndex = match.index;
          const endIndex = Math.min(startIndex + match[0].length, effectiveLength);
          if (startIndex >= effectiveLength || endIndex <= startIndex) {
            continue;
          }
          let overlap = false;
          for (let index = startIndex; index < endIndex; index += 1) {
            if (occupied[index]) {
              overlap = true;
              break;
            }
          }
          if (overlap) {
            continue;
          }
          const startColumn = columns[startIndex] ?? 0;
          const endColumn = (columns[endIndex - 1] ?? startColumn) + 1;
          const width = endColumn - startColumn;
          if (width <= 0) {
            continue;
          }
          if (!marker) {
            marker = terminal.registerMarker(row - anchorLine);
            if (!marker) {
              break;
            }
            current.markers.push(marker);
          }
          const decoration = terminal.registerDecoration({
            marker,
            x: startColumn,
            width,
            height: 1,
            foregroundColor: colors[rule.kind],
            layer: 'bottom',
          });
          if (!decoration) {
            continue;
          }
          current.decorations.push(decoration);
          for (let index = startIndex; index < endIndex; index += 1) {
            occupied[index] = 1;
          }
          created += 1;
          if (created >= MAX_SEMANTIC_DECORATIONS) {
            break;
          }
        }
      }
    }
  };

  const schedule = () => {
    if (disposed || frame !== 0) {
      return;
    }
    frame = requestAnimationFrame(refreshNow);
  };

  const disposables = [
    terminal.onWriteParsed(schedule),
    terminal.onScroll(schedule),
    terminal.onResize(schedule),
    terminal.onCursorMove(schedule),
  ];
  schedule();

  return {
    refresh: () => {
      clear();
      schedule();
    },
    dispose: () => {
      disposed = true;
      if (frame !== 0) {
        cancelAnimationFrame(frame);
        frame = 0;
      }
      for (const disposable of disposables) {
        disposable.dispose();
      }
      clear();
    },
  };
}
