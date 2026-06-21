import { describe, it, expect } from 'vitest';
import DnsBenchmark from '../pages/DnsBenchmark';
import { renderWithProviders, screen, waitFor, userEvent } from './helpers';

describe('DnsBenchmark', () => {
  it('renders domain input field', async () => {
    renderWithProviders(<DnsBenchmark />, { route: '/dns-benchmark' });

    await waitFor(() => {
      const input = screen.getByPlaceholderText('Domain to query');
      expect(input).toBeTruthy();
      // Default value should be "google.com"
      expect((input as HTMLInputElement).value).toBe('google.com');
    });
  });

  it('shows empty state before running', async () => {
    renderWithProviders(<DnsBenchmark />, { route: '/dns-benchmark' });

    // "DNS Benchmark" appears in both the h2 header and the h3 empty state
    await waitFor(() => {
      expect(screen.getAllByText('DNS Benchmark').length).toBeGreaterThanOrEqual(2);
      expect(screen.getByText(/Click "Run Benchmark" to start/)).toBeTruthy();
    });
  });

  it('shows results table after benchmark', async () => {
    renderWithProviders(<DnsBenchmark />, { route: '/dns-benchmark' });

    const user = userEvent.setup();

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Run Benchmark/i })).not.toBeDisabled();
    });

    await user.click(screen.getByRole('button', { name: /Run Benchmark/i }));

    await waitFor(() => {
      // Stats grid
      expect(screen.getByText('Servers Tested')).toBeTruthy();
      expect(screen.getByText('Fastest Server')).toBeTruthy();
      expect(screen.getByText('Best Latency')).toBeTruthy();

      // Table headers
      expect(screen.getByText('Server')).toBeTruthy();
      expect(screen.getByText('IP')).toBeTruthy();
      expect(screen.getByText('Avg')).toBeTruthy();
      expect(screen.getByText('Min')).toBeTruthy();
      expect(screen.getByText('Max')).toBeTruthy();
      expect(screen.getByText('Success')).toBeTruthy();

      // Result rows - server names from mockDnsReport
      // Cloudflare appears in both the stats grid (Fastest Server) and the table
      expect(screen.getByText('Google')).toBeTruthy();
      expect(screen.getAllByText('Cloudflare').length).toBeGreaterThanOrEqual(2);
      expect(screen.getByText('Quad9')).toBeTruthy();

      // IP addresses
      expect(screen.getByText('8.8.8.8')).toBeTruthy();
      expect(screen.getByText('1.1.1.1')).toBeTruthy();
      expect(screen.getByText('9.9.9.9')).toBeTruthy();
    });
  });

  it('highlights fastest DNS server', async () => {
    renderWithProviders(<DnsBenchmark />, { route: '/dns-benchmark' });

    const user = userEvent.setup();

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Run Benchmark/i })).not.toBeDisabled();
    });

    await user.click(screen.getByRole('button', { name: /Run Benchmark/i }));

    await waitFor(() => {
      // "Fastest" badge should appear next to the fastest server (Cloudflare)
      expect(screen.getByText('Fastest')).toBeTruthy();

      // The "Fastest Server" stat card should show the fastest server name
      // Cloudflare appears in both the stat card and the table, so use getAllByText
      const cloudflareEntries = screen.getAllByText('Cloudflare');
      expect(cloudflareEntries.length).toBeGreaterThanOrEqual(1);
    });
  });
});
