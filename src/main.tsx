import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import '@xterm/xterm/css/xterm.css';
import './styles/tokens.css';
import './styles/theme.css';
import './styles/global.css';
import './styles/app.css';
import './styles/sidebar.css';
import './styles/workspace.css';
import './styles/overlays.css';
import './styles/terminal.css';

import App from './App';

const rootElement = document.getElementById('root');

if (!rootElement) {
  throw new Error('Kordexa root element was not found.');
}

createRoot(rootElement).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
