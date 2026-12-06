import type { AppStatus } from '@/domain/models';

import type { PlaybackPort, TransportCommand } from '../ports';

export class TransportService {
  constructor(private readonly port: PlaybackPort) {}

  send(command: TransportCommand): Promise<AppStatus> {
    return this.port.transport(command);
  }
}
