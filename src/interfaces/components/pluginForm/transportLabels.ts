import type { PluginPlayerDraft, PluginTransport } from '@/domain/models';
import type { TranslationKey } from '@/i18n';

/** 传输方式在表单里的叫法。 */
export const TRANSPORT_LABEL_KEYS: Record<PluginTransport, TranslationKey> = {
  plugin: 'plugins.form.transport.plugin',
  mpv_ipc: 'plugins.form.transport.mpv_ipc',
  vlc_http: 'plugins.form.transport.vlc_http',
  launch: 'plugins.form.transport.launch',
};

/** 每种传输方式对作者的要求，一行说明。 */
export const TRANSPORT_HINT_KEYS: Record<PluginTransport, TranslationKey> = {
  plugin: 'plugins.form.transportHints.plugin',
  mpv_ipc: 'plugins.form.transportHints.mpv_ipc',
  vlc_http: 'plugins.form.transportHints.vlc_http',
  launch: 'plugins.form.transportHints.launch',
};

export interface TransportOption {
  value: PluginPlayerDraft['transport'];
  label: string;
}
