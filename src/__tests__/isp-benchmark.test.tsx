import { describe, it, expect } from 'vitest';
import IspBenchmark from '../pages/IspBenchmark';
import { renderWithProviders, screen, waitFor } from './helpers';

describe('IspBenchmark', () => {
  it('renders run benchmark button', async () => {
    renderWithProviders(<IspBenchmark />);

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Run ISP Benchmark/i })).toBeTruthy();
    });
  });

  it('shows results after benchmark', async () => {
    renderWithProviders(<IspBenchmark />);

    const user = (await import('@testing-library/user-event')).default.setup();

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Run ISP Benchmark/i })).not.toBeDisabled();
    });

    await user.click(screen.getByRole('button', { name: /Run ISP Benchmark/i }));

    await waitFor(() => {
      // Speed values appear in both results and history stats, use getAllByText
      expect(screen.getAllByText('95.4').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('42.1').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('12.3').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('3.2').length).toBeGreaterThanOrEqual(1);
      // Unit labels
      expect(screen.getAllByText('Mbps Download').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('Mbps Upload').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('ms Ping').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('ms Jitter').length).toBeGreaterThanOrEqual(1);
      // ISP metadata
      expect(screen.getByText(/ISP: Example ISP/)).toBeTruthy();
    });
  });

  it('shows ISP history when available', async () => {
    renderWithProviders(<IspBenchmark />);

    await waitFor(() => {
      // History section header
      expect(screen.getByText('ISP History')).toBeTruthy();

      // Stats cards
      expect(screen.getByText('Avg Download (Mbps)')).toBeTruthy();
      expect(screen.getByText('Avg Upload (Mbps)')).toBeTruthy();
      expect(screen.getByText('Best Ping (ms)')).toBeTruthy();
      expect(screen.getByText('Tests Run')).toBeTruthy();

      // Table headers
      expect(screen.getByText('Date')).toBeTruthy();
      expect(screen.getByText('Download')).toBeTruthy();
      expect(screen.getByText('Upload')).toBeTruthy();
      expect(screen.getByText('Ping')).toBeTruthy();
      expect(screen.getByText('ISP')).toBeTruthy();
      expect(screen.getByText('Public IP')).toBeTruthy();
    });
  });

  it('shows empty state when no history', async () => {
    renderWithProviders(<IspBenchmark />, {
      overrides: {
        get_isp_history: () => [],
      },
    });

    await waitFor(() => {
      // Button should still render
      expect(screen.getByRole('button', { name: /Run ISP Benchmark/i })).toBeTruthy();
      // History section should not appear when no history
      expect(screen.queryByText('ISP History')).toBeNull();
      // Stats cards should not appear
      expect(screen.queryByText('Avg Download (Mbps)')).toBeNull();
      expect(screen.queryByText('Tests Run')).toBeNull();
    });
  });
});
