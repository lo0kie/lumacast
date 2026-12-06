import type { ReactNode } from 'react';

interface FormSectionProps {
  step: number;
  title: string;
  description: string;
  action?: ReactNode;
  children: ReactNode;
}

/** A numbered block: users can tell "what this part is for" at a glance. */
export function FormSection({ step, title, description, action, children }: FormSectionProps) {
  return (
    <section className="flex flex-col gap-3 py-4">
      <div className="flex flex-wrap items-start justify-between gap-x-3 gap-y-2">
        <div className="flex min-w-0 items-start gap-2.5">
          <span
            aria-hidden="true"
            className="mt-0.5 grid h-5 w-5 shrink-0 place-items-center rounded-full bg-accent-soft text-[0.6875rem] font-semibold text-accent-text"
          >
            {step}
          </span>
          <div className="min-w-0">
            <h3 className="text-sm font-semibold text-fg">{title}</h3>
            <p className="mt-0.5 text-xs leading-relaxed text-muted">{description}</p>
          </div>
        </div>
        {action}
      </div>
      <div className="flex flex-col gap-3 sm:pl-[1.875rem]">{children}</div>
    </section>
  );
}
