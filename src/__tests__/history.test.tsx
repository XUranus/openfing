import { describe, it, expect } from 'vitest';
import ScanHistory from '../pages/History';
import { renderWithProviders, screen, waitFor } from './helpers';

describe('ScanHistory', () => {
  it('renders the page heading', async () => {
    renderWithProviders(<ScanHistory />, { route: '/history' });

    await waitFor(() => {
      expect(screen.getByText('Scan History')).toBeTruthy();
    });
  });

  it('shows stats cards with summary data', async () => {
    renderWithProviders(<ScanHistory />, { route: '/history' });

    await waitFor(() => {
      expect(screen.getByText('Total Scans')).toBeTruthy();
      expect(screen.getByText('Last Scan Devices')).toBeTruthy();
      expect(screen.getByText('Last Scan Duration')).toBeTruthy();

      // Default mock has 3 entries; first entry has 12 devices, 4500ms => 4.5s
      // Values appear in both stat cards and table — use getAllByText
      expect(screen.getAllByText('3').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('12').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('4.5s').length).toBeGreaterThanOrEqual(1);
    });
  });

  it('renders the "Devices Over Time" bar chart', async () => {
    renderWithProviders(<ScanHistory />, { route: '/history' });

    await waitFor(() => {
      expect(screen.getByText('Devices Over Time')).toBeTruthy();

      // Chart labels show device counts per entry
      expect(screen.getAllByText('12').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('10').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('11').length).toBeGreaterThanOrEqual(1);
    });
  });

  it('renders history table with correct headers and data', async () => {
    renderWithProviders(<ScanHistory />, { route: '/history' });

    await waitFor(() => {
      // Table headers
      expect(screen.getByText('#')).toBeTruthy();
      expect(screen.getByText('Time')).toBeTruthy();
      expect(screen.getByText('Devices')).toBeTruthy();
      expect(screen.getByText('Duration')).toBeTruthy();

      // Duration values from mock: 4500ms=4.5s, 3800ms=3.8s, 4200ms=4.2s
      expect(screen.getByText('3.8s')).toBeTruthy();
      expect(screen.getByText('4.2s')).toBeTruthy();
      // 4.5s appears in both stat card and table
      expect(screen.getAllByText('4.5s').length).toBeGreaterThanOrEqual(1);
    });
  });

  it('shows empty state when no history exists', async () => {
    renderWithProviders(<ScanHistory />, {
      route: '/history',
      overrides: {
        get_scan_history: () => [],
      },
    });

    await waitFor(() => {
      expect(screen.getByText('No scan history yet')).toBeTruthy();
      expect(screen.getByText('Run a network scan to start recording history.')).toBeTruthy();
    });
  });
});
