import type { AppStatus } from '@/domain/models';

import type { StatusPort } from '../ports';

export class StatusService {
  constructor(private readonly port: StatusPort) {}

  get(): Promise<AppStatus> {
    return this.port.getStatus();
  }

  subscribe(listener: (status: AppStatus) => void): () => void {
    return this.port.subscribeStatus(listener);
  }
}
