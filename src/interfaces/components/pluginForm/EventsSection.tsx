import { Code2 } from 'lucide-react';

import type { PluginDraft, PluginEventInfo } from '@/domain/models';
import { t } from '@/i18n';
import { Button } from '@/interfaces/components/Button';
import { EventPicker } from '@/interfaces/components/EventPicker';
import { ScrollArea } from '@/interfaces/components/ScrollArea';
import { HORIZONTAL_SCROLLBAR_OPTIONS } from '@/interfaces/lib/scrollbars';

import { FormSection } from './FormSection';

/** The stdin payload shape, shown so authors do not need the docs to start. */
const PAYLOAD_SAMPLE = `{
  "apiVersion": 1,
  "event": "playback.started",
  "timestamp": "2026-12-05T08:30:00Z",
  "session": {
    "uri": "http://…",
    "title": "演示影片",
    "durationSecs": 600,
    "positionSecs": 0,
    "state": "playing"
  },
  "volume": 80,
  "muted": false,
  "deviceRunning": true
}`;

interface EventsSectionProps {
  draft: PluginDraft;
  events: readonly PluginEventInfo[];
  scriptExt: string;
  disabled: boolean;
  onPatch: (changes: Partial<PluginDraft>) => void;
  /** 保存并打开入口脚本；参数是要打开的文件名。 */
  onOpenEditor: (file: string) => void;
}

/** 第 2 步（事件插件）：订阅哪些事件、入口脚本与载荷示例。 */
export function EventsSection({
  draft,
  events,
  scriptExt,
  disabled,
  onPatch,
  onOpenEditor,
}: EventsSectionProps) {
  return (
    <FormSection
      step={2}
      title={t('plugins.form.sections.events.title')}
      description={t('plugins.form.sections.events.description')}
      action={
        <span className="shrink-0 text-xs text-muted">
          {t('plugins.form.eventsSelected', { count: draft.events.length })}
        </span>
      }
    >
      <EventPicker
        events={events}
        value={draft.events}
        disabled={disabled}
        onChange={(next) => {
          onPatch({ events: next });
        }}
      />
      <p className="text-xs leading-relaxed text-muted">{t('plugins.form.eventsHint')}</p>

      <div className="flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-border bg-surface-2/40 px-3 py-2.5">
        <div className="min-w-0">
          <p className="text-xs font-medium text-fg">{t('plugins.form.entry')}</p>
          <p className="mt-0.5 truncate font-mono text-xs text-muted">
            {draft.entry || t('plugins.form.entryAuto', { ext: scriptExt })}
          </p>
        </div>
        <Button
          variant="secondary"
          size="sm"
          icon={<Code2 className="h-3.5 w-3.5" aria-hidden="true" />}
          disabled={disabled}
          onClick={() => {
            onOpenEditor(draft.entry.trim() || `main.${scriptExt}`);
          }}
        >
          {t('plugins.form.openEditor')}
        </Button>
      </div>

      <details className="rounded-[var(--radius-sm)] border border-border bg-surface-2/40 px-3 py-2 text-xs">
        <summary className="cursor-pointer font-medium text-muted select-none">
          {t('plugins.form.payloadTitle')}
        </summary>
        <p className="mt-2 leading-relaxed text-muted">{t('plugins.form.payloadHint')}</p>
        <ScrollArea
          className="mt-2 rounded-[var(--radius-sm)] bg-surface-3/60"
          options={HORIZONTAL_SCROLLBAR_OPTIONS}
        >
          <pre className="m-0 p-2 font-mono text-[0.6875rem] leading-relaxed text-fg">
            {PAYLOAD_SAMPLE}
          </pre>
        </ScrollArea>
      </details>
    </FormSection>
  );
}
