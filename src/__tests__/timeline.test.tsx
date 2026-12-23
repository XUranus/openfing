import { describe, it, expect } from 'vitest';
import Timeline from '../pages/Timeline';
import { renderWithProviders, screen, waitFor } from './helpers';

describe('Timeline', () => {
  it('renders the page heading', async () => {
    renderWithProviders(<Timeline />, { route: '/timeline' });

    await waitFor(() => {
      expect(screen.getByText('Event Timeline')).toBeTruthy();
    });
  });

  it('displays event badges for each event type', async () => {
    renderWithProviders(<Timeline />, { route: '/timeline' });

    await waitFor(() => {
      // Badge labels from EventBadge component
      // Some labels also appear as filter buttons, so use getAllByText
      expect(screen.getAllByText('Online').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('Offline').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('New Device').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('Latency').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('Internet Down').length).toBeGreaterThanOrEqual(1);
    });
  });

  it('shows IP addresses for events that have them', async () => {
    renderWithProviders(<Timeline />, { route: '/timeline' });

    await waitFor(() => {
      expect(screen.getByText('192.168.1.100')).toBeTruthy();
      expect(screen.getByText('192.168.1.105')).toBeTruthy();
      expect(screen.getByText('192.168.1.101')).toBeTruthy();
      expect(screen.getByText('192.168.1.1')).toBeTruthy();
    });
  });

  it('shows event detail text', async () => {
    renderWithProviders(<Timeline />, { route: '/timeline' });

    await waitFor(() => {
      expect(screen.getByText('Device came online')).toBeTruthy();
      expect(screen.getByText('New device discovered')).toBeTruthy();
      expect(screen.getByText('Device went offline')).toBeTruthy();
      expect(screen.getByText('Latency spike: 150ms')).toBeTruthy();
      expect(screen.getByText('Internet connection lost')).toBeTruthy();
    });
  });

  it('renders all filter buttons', async () => {
    renderWithProviders(<Timeline />, { route: '/timeline' });

    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'All' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'New Device' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Device Online' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Device Offline' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Latency Spike' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Internet Down' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Internet Up' })).toBeTruthy();
    });
  });

  it('filters events when a filter button is clicked', async () => {
    const user = (await import('@testing-library/user-event')).default.setup();
    renderWithProviders(<Timeline />, { route: '/timeline' });

    await waitFor(() => {
      expect(screen.getAllByText('Online').length).toBeGreaterThanOrEqual(1);
    });

    // Click "New Device" filter button
    await user.click(screen.getByRole('button', { name: 'New Device' }));

    // Only new_device event should be visible — its IP is 192.168.1.105
    await waitFor(() => {
      expect(screen.getByText('192.168.1.105')).toBeTruthy();
      // device_online event IP (192.168.1.100) should be filtered out
      expect(screen.queryByText('192.168.1.100')).toBeNull();
    });
  });

  it('shows empty state when no events exist', async () => {
    renderWithProviders(<Timeline />, {
      route: '/timeline',
      overrides: {
        get_timeline: () => [],
      },
    });

    await waitFor(() => {
      expect(screen.getByText('No events recorded yet')).toBeTruthy();
      expect(screen.getByText(/Events will appear as the monitor detects network changes/)).toBeTruthy();
    });
  });

  it('has a refresh button', async () => {
    renderWithProviders(<Timeline />, { route: '/timeline' });

    await waitFor(() => {
      const refreshBtn = screen.getByRole('button', { name: /Refresh/i });
      expect(refreshBtn).toBeTruthy();
      expect(refreshBtn).not.toBeDisabled();
    });
  });
});
