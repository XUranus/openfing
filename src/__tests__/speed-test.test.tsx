import { describe, it, expect } from 'vitest';
import SpeedTest from '../pages/SpeedTest';
import { renderWithProviders, screen, waitFor } from './helpers';
import { mockSpeedResult } from './mocks/fixtures';

describe('SpeedTest', () => {
  it('renders start test button', async () => {
    renderWithProviders(<SpeedTest />);

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Start Test/i })).toBeTruthy();
    });
  });

  it('shows "Testing..." state while test runs', async () => {
    let resolveTest!: (value: any) => void;
    renderWithProviders(<SpeedTest />, {
      overrides: {
        speed_test: () => new Promise((resolve) => { resolveTest = resolve; }),
      },
    });

    const user = (await import('@testing-library/user-event')).default.setup();

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Start Test/i })).not.toBeDisabled();
    });

    await user.click(screen.getByRole('button', { name: /Start Test/i }));

    // Should show testing state
    await waitFor(() => {
      expect(screen.getByText(/Testing\.\.\./i)).toBeTruthy();
    });

    // Resolve the test so cleanup doesn't hang
    resolveTest(mockSpeedResult);
  });

  it('displays download/upload/ping/jitter results after test', async () => {
    renderWithProviders(<SpeedTest />);

    const user = (await import('@testing-library/user-event')).default.setup();

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Start Test/i })).not.toBeDisabled();
    });

    await user.click(screen.getByRole('button', { name: /Start Test/i }));

    // Wait for results to appear
    await waitFor(() => {
      // Speed unit labels
      expect(screen.getByText(/Mbps Download/)).toBeTruthy();
      expect(screen.getByText(/Mbps Upload/)).toBeTruthy();
      expect(screen.getByText(/ms Ping/)).toBeTruthy();
      expect(screen.getByText(/ms Jitter/)).toBeTruthy();
      // Server name
      expect(screen.getByText(/Server: speedtest\.example\.com/)).toBeTruthy();
    });
  });

  it('shows speed history chart and stats when history exists', async () => {
    renderWithProviders(<SpeedTest />);

    // History loads on mount via get_speed_history
    await waitFor(() => {
      // History section header
      expect(screen.getByText('Speed History')).toBeTruthy();

      // Stats cards
      expect(screen.getByText('Avg Download (Mbps)')).toBeTruthy();
      expect(screen.getByText('Avg Upload (Mbps)')).toBeTruthy();
      expect(screen.getByText('Best Ping (ms)')).toBeTruthy();
      expect(screen.getByText('Tests Run')).toBeTruthy();

      // Chart legend - "Download" and "Upload" appear in both legend and table headers
      // so use getAllByText to verify they exist
      expect(screen.getAllByText('Download').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('Upload').length).toBeGreaterThanOrEqual(1);
    });
  });

  it('shows history table with entries', async () => {
    renderWithProviders(<SpeedTest />);

    await waitFor(() => {
      // Table headers
      expect(screen.getByText('Date')).toBeTruthy();
      expect(screen.getByText('Ping')).toBeTruthy();
      expect(screen.getByText('Jitter')).toBeTruthy();
      expect(screen.getByText('Server')).toBeTruthy();

      // Should have history entries with formatted values
      // "90.1 Mbps" appears in the table row for the first history entry
      expect(screen.getAllByText(/90\.1 Mbps/).length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText(/40\.5 Mbps/).length).toBeGreaterThanOrEqual(1);

      // Ping values appear multiple times (in table rows), so use getAllByText
      expect(screen.getAllByText(/15\.0 ms/).length).toBeGreaterThanOrEqual(1);
    });
  });
});
