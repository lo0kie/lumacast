import { Play, RotateCcw, Square, Volume2 } from 'lucide-react';
import type { LucideIcon } from 'lucide-react';

import { t, type TranslationKey } from '@/i18n';
import {
  Accordion,
  AccordionContent,
  AccordionHeader,
  AccordionItem,
  AccordionTrigger,
} from '@/interfaces/components/Accordion';
import { PageHeader } from '@/interfaces/components/PageHeader';
import { SectionHeading } from '@/interfaces/components/SectionHeading';

const STEP_KEYS: readonly TranslationKey[] = [
  'help.steps.one',
  'help.steps.two',
  'help.steps.three',
  'help.steps.four',
];

const CONTROL_ITEMS: readonly { icon: LucideIcon; key: TranslationKey }[] = [
  { icon: Play, key: 'help.controls.play' },
  { icon: RotateCcw, key: 'help.controls.seek' },
  { icon: Volume2, key: 'help.controls.volume' },
  { icon: Square, key: 'help.controls.stop' },
];

const FAQ: readonly { question: TranslationKey; answer: TranslationKey }[] = [
  { question: 'help.faq.findQuestion', answer: 'help.faq.findAnswer' },
  { question: 'help.faq.soundQuestion', answer: 'help.faq.soundAnswer' },
  { question: 'help.faq.playbackQuestion', answer: 'help.faq.playbackAnswer' },
  { question: 'help.faq.networkQuestion', answer: 'help.faq.networkAnswer' },
];

export function HelpPage() {
  return (
    <div className="page-body">
      <PageHeader title={t('help.title')} />

      <div className="help-grid">
        <section className="panel-group" aria-labelledby="help-steps-title">
          <SectionHeading id="help-steps-title" title={t('help.steps.title')} />
          <div className="panel">
            <div className="panel-body">
              <ol className="help-list">
                {STEP_KEYS.map((key, index) => (
                  <li key={key} className="help-step">
                    <span className="step-index">{index + 1}</span>
                    <span>{t(key)}</span>
                  </li>
                ))}
              </ol>
            </div>
          </div>
        </section>

        <section className="panel-group" aria-labelledby="help-controls-title">
          <SectionHeading id="help-controls-title" title={t('help.controls.title')} />
          <div className="panel">
            <div className="panel-body">
              <ul className="help-list">
                {CONTROL_ITEMS.map((item) => {
                  const Icon = item.icon;
                  return (
                    <li key={item.key} className="help-control">
                      <span className="help-control-icon">
                        <Icon className="h-3.5 w-3.5" aria-hidden="true" />
                      </span>
                      <span>{t(item.key)}</span>
                    </li>
                  );
                })}
              </ul>
            </div>
          </div>
        </section>

        <section className="panel-group help-card--wide" aria-labelledby="help-faq-title">
          <SectionHeading id="help-faq-title" title={t('help.faq.title')} />
          <div className="panel">
            <div className="panel-body">
              <Accordion type="multiple" className="faq-list">
                {FAQ.map((item) => (
                  <AccordionItem key={item.question} value={item.question}>
                    <AccordionHeader>
                      <AccordionTrigger>{t(item.question)}</AccordionTrigger>
                    </AccordionHeader>
                    <AccordionContent>
                      <p className="pr-6 text-xs leading-relaxed text-muted">{t(item.answer)}</p>
                    </AccordionContent>
                  </AccordionItem>
                ))}
              </Accordion>
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
