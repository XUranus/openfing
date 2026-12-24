import { describe, it, expect } from 'vitest';
import { render } from '@testing-library/react';
import IpAddress, { splitIpForMask } from '../components/IpAddress';

describe('IpAddress', () => {
  it('bolds only the device octet under /24', () => {
    expect(splitIpForMask('192.168.2.1', '255.255.255.0')).toEqual({
      prefix: '192.168.2.',
      host: '1',
    });
    const { container } = render(<IpAddress ip="192.168.2.1" netmask="255.255.255.0" />);
    const host = container.querySelector('strong.ip-host');
    expect(host?.textContent).toBe('1');
    expect(container.textContent).toBe('192.168.2.1');
  });

  it('bolds the last two octets under /16', () => {
    expect(splitIpForMask('10.20.30.40', '255.255.0.0')).toEqual({
      prefix: '10.20.',
      host: '30.40',
    });
  });

  it('handles /32 and invalid masks safely', () => {
    expect(splitIpForMask('192.168.2.1', '255.255.255.255')).toEqual({
      prefix: '192.168.2.1',
      host: '',
    });
    expect(splitIpForMask('192.168.2.1', null)).toEqual({
      prefix: '192.168.2.',
      host: '1',
    });
  });
});
