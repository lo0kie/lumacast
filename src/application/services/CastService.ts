import type { AppStatus } from '@/domain/models';

import type { CastPort } from '../ports';

export class CastService {
  constructor(private readonly port: CastPort) {}

  select(adapterId?: string): Promise<AppStatus> {
    return this.port.selectCast(adapterId);
  }

  dismiss(): Promise<AppStatus> {
    return this.port.dismissCast();
  }

  openPicker(): Promise<AppStatus> {
    return this.port.openCastPicker();
  }

  closePicker(): Promise<void> {
    return this.port.closeCastPicker();
  }
}
