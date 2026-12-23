import { describe, it, expect } from 'vitest';
import TraceroutePage from '../pages/TraceroutePage';
import { renderWithProviders, screen, waitFor, userEvent } from './helpers';

describe('TraceroutePage', () => {
  it('renders target input', async () => {
    renderWithProviders(<TraceroutePage />, { route: '/traceroute' });

    await waitFor(() => {
      const input = screen.getByPlaceholderText('IP or hostname');
      expect(input).toBeTruthy();
    });
  });

  it('shows empty state before running', async () => {
    renderWithProviders(<TraceroutePage />, { route: '/traceroute' });

    // "Traceroute" appears in both the h2 header and the h3 empty state
    await waitFor(() => {
      expect(screen.getAllByText('Traceroute').length).toBeGreaterThanOrEqual(2);
      expect(screen.getByText(/Trace the network path to a target host/)).toBeTruthy();
    });
  });

  it('shows hop table after traceroute', async () => {
    renderWithProviders(<TraceroutePage />, { route: '/traceroute' });

    const user = userEvent.setup();

    // Type a target first (button is disabled when target is empty)
    await waitFor(() => {
      expect(screen.getByPlaceholderText('IP or hostname')).toBeTruthy();
    });

    const input = screen.getByPlaceholderText('IP or hostname');
    await user.type(input, '8.8.8.8');

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Trace/i })).not.toBeDisabled();
    });

    await user.click(screen.getByRole('button', { name: /Trace/i }));

    await waitFor(() => {
      // Stats grid
      expect(screen.getByText('Hops')).toBeTruthy();
      expect(screen.getByText('Target')).toBeTruthy();
      expect(screen.getByText('Total Time')).toBeTruthy();

      // Table headers
      expect(screen.getByText('Hop')).toBeTruthy();
      expect(screen.getByText('IP')).toBeTruthy();
      expect(screen.getByText('Hostname')).toBeTruthy();
      expect(screen.getByText('RTT')).toBeTruthy();

      // Hop data from mockTracerouteResult
      // 8.8.8.8 appears in both the stats grid (Target) and the hop table
      expect(screen.getByText('router.local')).toBeTruthy();
      expect(screen.getByText('dns.google')).toBeTruthy();
      expect(screen.getByText('192.168.1.1')).toBeTruthy();
      expect(screen.getAllByText('8.8.8.8').length).toBeGreaterThanOrEqual(2);

      // RTT values
      expect(screen.getByText('1.2ms')).toBeTruthy();
      expect(screen.getByText('5.4ms')).toBeTruthy();
      expect(screen.getByText('12.1ms')).toBeTruthy();
    });
  });
});
