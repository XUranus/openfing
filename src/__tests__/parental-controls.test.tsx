import { describe, it, expect } from 'vitest';
import ParentalControls from '../pages/ParentalControls';
import { renderWithProviders, screen, waitFor } from './helpers';
import { mockScheduleRules } from './mocks/fixtures';

describe('ParentalControls', () => {
  it('renders existing schedule rules', async () => {
    renderWithProviders(<ParentalControls />, {
      overrides: {
        get_schedule_rules: () => mockScheduleRules,
      },
    });

    await waitFor(() => {
      // Both rules have block_start_hour 22, so "22:00" appears twice
      expect(screen.getAllByText(/22:00/).length).toBeGreaterThanOrEqual(2);
      expect(screen.getAllByText(/07:00/).length).toBeGreaterThanOrEqual(2);
      // Device IPs appear in both <strong> and <span> within each rule card
      expect(screen.getAllByText('192.168.1.100').length).toBeGreaterThanOrEqual(2);
      expect(screen.getAllByText('192.168.1.101').length).toBeGreaterThanOrEqual(2);
    });
  });

  it('shows day picker with active days in the add schedule form', async () => {
    renderWithProviders(<ParentalControls />);

    const user = (await import('@testing-library/user-event')).default.setup();

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Add Rule/i })).toBeTruthy();
    });

    // Click "Add Rule" to open the form
    await user.click(screen.getByRole('button', { name: /Add Rule/i }));

    await waitFor(() => {
      expect(screen.getByText('New Schedule Rule')).toBeTruthy();
      // All 7 day buttons should be visible
      expect(screen.getByRole('button', { name: 'Mon' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Tue' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Wed' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Thu' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Fri' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Sat' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Sun' })).toBeTruthy();
    });
  });

  it('shows add schedule form with device, time, and days fields', async () => {
    renderWithProviders(<ParentalControls />, {
      overrides: {
        get_schedule_rules: () => [],
      },
    });

    const user = (await import('@testing-library/user-event')).default.setup();

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Add Rule/i })).toBeTruthy();
    });

    await user.click(screen.getByRole('button', { name: /Add Rule/i }));

    await waitFor(() => {
      // Form title
      expect(screen.getByText('New Schedule Rule')).toBeTruthy();
      // Form labels
      expect(screen.getByText('Device')).toBeTruthy();
      expect(screen.getByText('Block From')).toBeTruthy();
      expect(screen.getByText('Block Until')).toBeTruthy();
      expect(screen.getByText('Days')).toBeTruthy();
      // Select device placeholder
      expect(screen.getByText('Select device...')).toBeTruthy();
      // Submit and cancel buttons inside form
      expect(screen.getByRole('button', { name: 'Cancel' })).toBeTruthy();
    });
  });

  it('shows empty state when no rules', async () => {
    renderWithProviders(<ParentalControls />, {
      overrides: {
        get_schedule_rules: () => [],
      },
    });

    await waitFor(() => {
      expect(screen.getByText('No schedule rules configured')).toBeTruthy();
      expect(screen.getByText(/Add a rule to start blocking devices on a schedule/)).toBeTruthy();
    });
  });
});
