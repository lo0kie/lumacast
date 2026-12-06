import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';

import { HORIZONTAL_SCROLLBAR_OPTIONS } from '@/interfaces/lib/scrollbars';

import { DialogHeader, DialogShell } from './DialogShell';
import { ScrollArea } from './ScrollArea';

interface MarkdownDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  markdown: string;
  /** Links leave the WebView through the system browser in the desktop app. */
  onOpenLink: (url: string) => Promise<void>;
}

/** Modal viewer for long-form Markdown (licenses, release notes). */
export function MarkdownDialog({
  open,
  onOpenChange,
  title,
  description,
  markdown,
  onOpenLink,
}: MarkdownDialogProps) {
  return (
    <DialogShell
      open={open}
      onOpenChange={onOpenChange}
      className="flex h-[min(86dvh,48rem)] w-[min(calc(100vw-1rem),52rem)] flex-col overflow-hidden"
    >
      <DialogHeader title={title} {...(description === undefined ? {} : { description })} />

      <ScrollArea className="min-h-0 flex-1">
        <div className="markdown-body px-4 py-4 sm:px-5">
          <ReactMarkdown
            remarkPlugins={[remarkGfm]}
            components={{
              a({ href, children }) {
                const external = Boolean(href?.startsWith('http'));
                return (
                  <a
                    href={href}
                    target={external ? '_blank' : undefined}
                    rel={external ? 'noopener noreferrer' : undefined}
                    onClick={(event) => {
                      if (!href || !external) return;
                      event.preventDefault();
                      void onOpenLink(href).catch(() => undefined);
                    }}
                  >
                    {children}
                  </a>
                );
              },
              pre({ children }) {
                return (
                  <ScrollArea className="markdown-pre" options={HORIZONTAL_SCROLLBAR_OPTIONS}>
                    <pre>{children}</pre>
                  </ScrollArea>
                );
              },
              table({ children }) {
                return (
                  <ScrollArea className="markdown-table" options={HORIZONTAL_SCROLLBAR_OPTIONS}>
                    <table>{children}</table>
                  </ScrollArea>
                );
              },
            }}
          >
            {markdown}
          </ReactMarkdown>
        </div>
      </ScrollArea>
    </DialogShell>
  );
}
