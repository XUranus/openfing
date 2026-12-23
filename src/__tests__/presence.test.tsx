import { describe, it, expect } from 'vitest';
import userEvent from '@testing-library/user-event';
import Presence from '../pages/Presence';
import { renderWithProviders, screen, waitFor } from './helpers';

describe('Presence', () => {
  it('renders the page heading', async () => {
    renderWithProviders(<Presence />);
    await waitFor(() => {
      expect(screen.getByText('Presence')).toBeTruthy();
    });
  });

  it('shows stats with home and away counts', async () => {
    renderWithProviders(<Presence />);
    await waitFor(() => {
      expect(screen.getByText('Home')).toBeTruthy();
      expect(screen.getByText('Away')).toBeTruthy();
      expect(screen.getByText('Total Tracked')).toBeTruthy();
    });
  });

  it('renders online devices in home tab', async () => {
    renderWithProviders(<Presence />);
    await waitFor(() => {
      expect(screen.getByText(/192\.168\.1\.100/)).toBeTruthy();
      expect(screen.getByText('router.local')).toBeTruthy();
    });
  });

  it('renders offline devices after switching to away tab', async () => {
    const user = userEvent.setup();
    renderWithProviders(<Presence />);
    await waitFor(() => {
      expect(screen.getByText(/192\.168\.1\.100/)).toBeTruthy();
    });

    // Click the "Away" segmented control button
    const awayBtn = screen.getByText(/Away \(/);
    await user.click(awayBtn);

    await waitFor(() => {
      expect(screen.getByText(/192\.168\.1\.101/)).toBeTruthy();
    });
  });

  it('loads presence data on mount', async () => {
    renderWithProviders(<Presence />);
    await waitFor(() => {
      expect(screen.getByText(/Apple Inc/)).toBeTruthy();
    });
  });

  it('shows refresh button', async () => {
    renderWithProviders(<Presence />);
    await waitFor(() => {
      expect(screen.getByText('Refresh')).toBeTruthy();
    });
  });

  it('shows activity history placeholder when no device selected', async () => {
    renderWithProviders(<Presence />);
    await waitFor(() => {
      expect(screen.getByText('Select a device to view its history')).toBeTruthy();
    });
  });

  it('loads device history when a device is clicked', async () => {
    const user = userEvent.setup();
    renderWithProviders(<Presence />);
    await waitFor(() => {
      expect(screen.getByText('test-laptop')).toBeTruthy();
    });

    // Click on the device card
    const deviceName = screen.getByText('test-laptop');
    await user.click(deviceName);

    await waitFor(() => {
      expect(screen.getAllByText('Arrived').length).toBeGreaterThan(0);
      expect(screen.getAllByText('Left').length).toBeGreaterThan(0);
    });
  });
});
