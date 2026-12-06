import type { PluginDraft } from '@/domain/models';
import { t } from '@/i18n';
import { Field } from '@/interfaces/components/Field';
import { TextInput } from '@/interfaces/components/TextInput';

import { FormSection } from './FormSection';

interface BasicSectionProps {
  draft: PluginDraft;
  disabled: boolean;
  onPatch: (changes: Partial<PluginDraft>) => void;
}

/** 第 1 步：名称、版本与说明。 */
export function BasicSection({ draft, disabled, onPatch }: BasicSectionProps) {
  return (
    <FormSection
      step={1}
      title={t('plugins.form.sections.basic.title')}
      description={t('plugins.form.sections.basic.description')}
    >
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-[1fr_7rem]">
        <Field label={t('plugins.form.name')} htmlFor="plugin-form-name">
          <TextInput
            id="plugin-form-name"
            value={draft.name}
            placeholder="Hello World"
            disabled={disabled}
            onChange={(event) => {
              onPatch({ name: event.target.value });
            }}
          />
        </Field>
        <Field label={t('plugins.form.version')} htmlFor="plugin-form-version">
          <TextInput
            id="plugin-form-version"
            value={draft.version}
            placeholder="1.0.0"
            disabled={disabled}
            onChange={(event) => {
              onPatch({ version: event.target.value });
            }}
          />
        </Field>
      </div>

      <Field
        label={t('plugins.form.descriptionLabel')}
        hint={t('plugins.form.descriptionHint')}
        htmlFor="plugin-form-description"
      >
        <TextInput
          id="plugin-form-description"
          value={draft.description}
          clearable={false}
          disabled={disabled}
          onChange={(event) => {
            onPatch({ description: event.target.value });
          }}
        />
      </Field>
    </FormSection>
  );
}
