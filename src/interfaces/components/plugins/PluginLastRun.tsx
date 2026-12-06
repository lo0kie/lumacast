import type { PluginRunInfo } from '@/domain/models';
import { t } from '@/i18n';
import { ErrorHint } from '@/interfaces/components/ErrorHint';

/** Last run summary plus a collapsed tail of the process output. */
export function PluginLastRun({ run }: { run: PluginRunInfo }) {
  const result = run.timedOut
    ? t('plugins.runTimeout')
    : run.ok
      ? t('plugins.runOk')
      : t('plugins.runFailed');
  const meta =
    run.exitCode === null
      ? t('plugins.lastRunNoExit', { event: run.event, duration: run.durationMs })
      : t('plugins.lastRunMeta', {
          event: run.event,
          duration: run.durationMs,
          code: run.exitCode,
        });
  const output = [
    run.stderr ? `[stderr]\\n${run.stderr}` : '',
    run.stdout ? `[stdout]\\n${run.stdout}` : '',
  ]
    .filter(Boolean)
    .join('\\n');
  const summary = (
    <span>
      {t('plugins.lastRun')} · {result} · {meta}
    </span>
  );

  return (
    <div className="mt-1.5">
      {run.ok ? (
        <p className="text-xs text-muted">{summary}</p>
      ) : (
        <ErrorHint className="text-xs">{summary}</ErrorHint>
      )}
      {run.error ? <ErrorHint>{run.error}</ErrorHint> : null}
      {output ? (
        <details className="mt-1">
          <summary className="focus-ring cursor-pointer text-xs text-muted hover:text-fg">
            {t('plugins.output')}
          </summary>
          <pre className="mt-1 max-h-40 overflow-auto whitespace-pre-wrap break-all rounded-[var(--radius-sm)] border border-border bg-surface-2 px-2 py-1.5 font-mono text-[11px] leading-relaxed text-muted">
            {output}
          </pre>
        </details>
      ) : null}
    </div>
  );
}
