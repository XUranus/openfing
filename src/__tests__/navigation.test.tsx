import { describe, it, expect } from 'vitest';
import { render, within } from '@testing-library/react';
import App from '../App';
import { setupMocks, screen, waitFor } from './helpers';

function renderApp(overrides?: Record<string, (...args: any[]) => any>) {
  setupMocks(overrides);
  // HashRouter needs a hash to resolve the initial route
  window.location.hash = '#/';
  return render(<App />);
}

const NAV_LINKS = [
  'Dashboard', 'Devices', 'Topology', 'Presence', 'Timeline',
  'Speed Test', 'Security', 'Insights', 'History', 'DNS',
  'Traceroute', 'Health', 'Outages', 'Parental', 'ISP', 'WiFi',
  'Bandwidth', 'Automation', 'Settings',
];

// Both the desktop sidebar and mobile bottom nav use <nav>; pick sidebar.
function sidebar() {
  return screen.getAllByRole('navigation')[0];
}

describe('Navigation', () => {
  it('renders sidebar with logo "OpenFing"', async () => {
    renderApp();

    await waitFor(() => {
      expect(screen.getByText('OpenFing')).toBeTruthy();
    });
  });

  it('shows all 15 nav links', async () => {
    renderApp();

    await waitFor(() => {
      const nav = sidebar();
      for (const link of NAV_LINKS) {
        expect(within(nav).getByText(link)).toBeTruthy();
      }
    });
  });

  it('clicking "Devices" nav link navigates to devices page', async () => {
    renderApp();

    const user = (await import('@testing-library/user-event')).default.setup();

    await waitFor(() => {
      const nav = sidebar();
      expect(within(nav).getByText('Devices')).toBeTruthy();
    });

    const nav = sidebar();
    await user.click(within(nav).getByText('Devices'));

    await waitFor(() => {
      expect(screen.getByText(/No devices found/i)).toBeTruthy();
    });
  });

  it('clicking "Speed Test" nav link navigates to speed test page', async () => {
    renderApp();

    const user = (await import('@testing-library/user-event')).default.setup();

    await waitFor(() => {
      const nav = sidebar();
      expect(within(nav).getByText('Speed Test')).toBeTruthy();
    });

    const nav = sidebar();
    await user.click(within(nav).getByText('Speed Test'));

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Start Test/i })).toBeTruthy();
    });
  });

  it('clicking "Settings" nav link navigates to settings page', async () => {
    renderApp();

    const user = (await import('@testing-library/user-event')).default.setup();

    await waitFor(() => {
      const nav = sidebar();
      expect(within(nav).getByText('Settings')).toBeTruthy();
    });

    const nav = sidebar();
    await user.click(within(nav).getByText('Settings'));

    await waitFor(() => {
      // Settings page has an "Appearance" section heading
      expect(screen.getByText('Appearance')).toBeTruthy();
    });
  });

  it('default route "/" shows Dashboard', async () => {
    renderApp();

    await waitFor(() => {
      // "Dashboard" appears in both nav link and page heading;
      // use getByRole to find the h2 heading specifically
      const headings = screen.getAllByRole('heading', { name: 'Dashboard' });
      expect(headings.length).toBeGreaterThanOrEqual(1);
      expect(screen.getByText('Total Devices')).toBeTruthy();
      expect(screen.getByText('Online')).toBeTruthy();
    });
  });
});
