import { describe, it, expect } from 'vitest';
import Settings from '../pages/Settings';
import { renderWithProviders, screen, waitFor } from './helpers';
describe('Settings', () => {
  it('loads and displays current settings', async () => {
    renderWithProviders(<Settings />);

    // Should show loading first, then the settings page
    await waitFor(() => {
      expect(screen.getByText('Settings')).toBeTruthy();
    });

    // Should show the Save button
    expect(screen.getByRole('button', { name: /Save/i })).toBeTruthy();
  });

  it('shows theme selector', async () => {
    renderWithProviders(<Settings />);

    await waitFor(() => {
      expect(screen.getByText('Settings')).toBeTruthy();
    });

    // Appearance section
    expect(screen.getByText('Appearance')).toBeTruthy();

    // Theme label and select
    expect(screen.getByText('Theme')).toBeTruthy();

    // Theme options
    expect(screen.getByRole('option', { name: 'System' })).toBeTruthy();
    expect(screen.getByRole('option', { name: 'Light' })).toBeTruthy();
    expect(screen.getByRole('option', { name: 'Dark' })).toBeTruthy();
  });

  it('shows scan settings (concurrency, timeout)', async () => {
    renderWithProviders(<Settings />);

    await waitFor(() => {
      expect(screen.getByText('Settings')).toBeTruthy();
    });

    // Scanning section
    expect(screen.getByText('Scanning')).toBeTruthy();

    // Scan Timeout
    expect(screen.getByText('Scan Timeout (ms)')).toBeTruthy();
    expect(screen.getByDisplayValue('3000')).toBeTruthy();

    // Port Scan Concurrency
    expect(screen.getByText('Port Scan Concurrency')).toBeTruthy();
    expect(screen.getByDisplayValue('50')).toBeTruthy();

    // Auto Scan on Start checkbox
    expect(screen.getByText('Auto Scan on Start')).toBeTruthy();

    // Extended Port Scan
    expect(screen.getByText(/Extended Port Scan/)).toBeTruthy();

    // Auto Scan Interval
    expect(screen.getByText('Auto Scan Interval')).toBeTruthy();
  });

  it('shows notification toggles', async () => {
    renderWithProviders(<Settings />);

    await waitFor(() => {
      expect(screen.getByText('Settings')).toBeTruthy();
    });

    // Notifications section
    expect(screen.getByText('Notifications')).toBeTruthy();

    // Notify on New Devices
    expect(screen.getByText('Notify on New Devices')).toBeTruthy();

    // Email Notifications
    expect(screen.getByText('Email Notifications')).toBeTruthy();

    // Webhook Notifications
    expect(screen.getByText('Webhook Notifications')).toBeTruthy();
  });

  it('shows monitor settings', async () => {
    renderWithProviders(<Settings />);

    await waitFor(() => {
      expect(screen.getByText('Settings')).toBeTruthy();
    });

    // Security section (includes auto-block)
    expect(screen.getByText('Security')).toBeTruthy();
    expect(screen.getByText('Auto-block Unknown Devices')).toBeTruthy();

    // Parental Controls section
    expect(screen.getByText('Parental Controls')).toBeTruthy();
    expect(screen.getByText(/Daily Time Limit/)).toBeTruthy();

    // Storage section
    expect(screen.getByText('Storage')).toBeTruthy();
    expect(screen.getByText('Database Path')).toBeTruthy();
    expect(screen.getByDisplayValue('~/.openfing/openfing.db')).toBeTruthy();
  });
});
