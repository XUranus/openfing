import { render, type RenderResult } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import type { ReactElement } from 'react';
import { ScanProvider } from '../context/ScanContext';
import { I18nProvider } from '../i18n';
import { mockCommands, clearMocks } from './mocks/tauri';
import { getDefaultMocks } from './mocks/fixtures';

export function setupMocks(overrides?: Record<string, (...args: any[]) => any>) {
  clearMocks();
  mockCommands(getDefaultMocks());
  if (overrides) mockCommands(overrides);
}

export function renderWithProviders(
  ui: ReactElement,
  { route = '/', overrides }: { route?: string; overrides?: Record<string, (...args: any[]) => any> } = {},
): RenderResult {
  setupMocks(overrides);
  return render(
    <MemoryRouter initialEntries={[route]}>
      <I18nProvider>
        <ScanProvider>{ui}</ScanProvider>
      </I18nProvider>
    </MemoryRouter>,
  );
}

export function renderApp(
  overrides?: Record<string, (...args: any[]) => any>,
): RenderResult {
  setupMocks(overrides);
  // Lazy import App to ensure mocks are registered first
  const App = require('../App').default;
  return render(<App />);
}

export { screen, waitFor, within } from '@testing-library/react';
export { userEvent } from '@testing-library/user-event';
