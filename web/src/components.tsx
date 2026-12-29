import type { ComponentChildren as Child, JSX } from 'preact'
import { AlertCircle, ChevronDown, CircleCheck, Info, X, ArrowLeft } from 'lucide-preact'
import { ui } from './state'
import { number } from './types'

type Basic = { children?: Child; class?: string }
type Action = { label: string; onClick: () => void; disabled?: boolean }
export function IconButton({ label, children, onClick, disabled, class: c }: Basic & Action) {
  return (
    <button
      type="button"
      class={'icon ' + (c || '')}
      title={label}
      aria-label={label}
      disabled={disabled}
      onClick={onClick}
    >
      {children}
    </button>
  )
}
export function Title({ text, children, tools }: { text: string; children?: Child; tools?: Child }) {
  return (
    <div class="topline">
      <div>
        <h1>{text}</h1>
        {children && <p>{children}</p>}
      </div>
      {tools}
    </div>
  )
}
export function Bar({
  children,
  back = 'Späť',
  onBack = ui.back,
}: {
  children?: Child
  back?: string
  onBack?: () => void
}) {
  return (
    <footer>
      <div class="bar">
        <button class="back" onClick={onBack}>
          <ArrowLeft />
          {back}
        </button>
        <div class="grow" />
        {children}
      </div>
    </footer>
  )
}
export function Panel({
  title,
  extra,
  children,
  class: c,
  sub,
}: Basic & { title?: Child; extra?: Child; sub?: Child }) {
  return (
    <section class={'panel ' + (c || '')}>
      {(title || extra) && (
        <div class="row">
          <div class="grow">
            <h2>{title}</h2>
            {sub && <p class="sm">{sub}</p>}
          </div>
          {extra}
        </div>
      )}
      {children}
    </section>
  )
}
export function Fold({ title, children, open, class: c }: Basic & { title: Child; open?: boolean }) {
  return (
    <details class={'fold ' + (c || '')} open={open}>
      <summary>
        {title}
        <ChevronDown />
      </summary>
      <div class="stack">{children}</div>
    </details>
  )
}
type NoteProps = Basic & { kind?: 'error' | 'ok' | 'warn' | 'info'; dismiss?: () => void }
export function Note({ children, kind = 'info', dismiss, class: c }: NoteProps) {
  const Icon = kind === 'ok' ? CircleCheck : kind === 'info' ? Info : AlertCircle
  return (
    <div role={kind === 'error' ? 'alert' : 'status'} class={'note ' + kind + ' ' + (c || '')}>
      <Icon />
      <div class="grow">{children}</div>
      {dismiss && (
        <IconButton label="Zavrieť" onClick={dismiss}>
          <X />
        </IconButton>
      )}
    </div>
  )
}
export function Notice() {
  return ui.error || ui.message ? (
    <Note
      class="notice"
      kind={ui.error ? 'error' : 'ok'}
      dismiss={() => {
        ui.clear()
        ui.refresh()
      }}
    >
      {ui.error || ui.message}
    </Note>
  ) : null
}
type FieldBase = Basic & { label: Child; hint?: Child; disabled?: boolean }
export function Field({ label, hint, children, class: c }: FieldBase) {
  return (
    <label class={'field ' + (c || '')}>
      <span>{label}</span>
      {children}
      {hint && <small>{hint}</small>}
    </label>
  )
}
export function Text({
  label,
  value,
  set,
  unit,
  hint,
  disabled,
  placeholder,
  class: c,
  numeric,
  onBlur,
}: FieldBase & {
  value: string
  set: (v: string) => void
  unit?: string
  placeholder?: string
  numeric?: boolean
  onBlur?: () => void
}) {
  return (
    <Field label={label} hint={hint} class={c}>
      <span class="text-wrap">
        <input
          type="text"
          inputMode={numeric ? 'decimal' : undefined}
          disabled={disabled}
          value={value}
          onInput={(e) => set(e.currentTarget.value)}
          onBlur={onBlur}
          placeholder={placeholder}
          autoComplete="off"
        />
        {unit && <span class="unit">{unit}</span>}
      </span>
    </Field>
  )
}
export type Choices = Record<string, string> | [string, string][]
const items = (choices: Choices) => (Array.isArray(choices) ? choices : Object.entries(choices))
export function Select<T extends string>({
  label,
  hint,
  disabled,
  class: c,
  value,
  set,
  choices,
}: FieldBase & { value: T; set: (v: T) => void; choices: Choices }) {
  return (
    <Field label={label} hint={hint} class={c}>
      <span class="select">
        <select disabled={disabled} value={value} onChange={(e) => set(e.currentTarget.value as T)}>
          {items(choices).map(([v, name]) => (
            <option key={v} value={v}>
              {name}
            </option>
          ))}
        </select>
        <ChevronDown />
      </span>
    </Field>
  )
}
export function Toggle({
  label,
  checked,
  set,
  disabled,
  hint,
  class: c,
}: FieldBase & { checked: boolean; set: (b: boolean) => void }) {
  return (
    <label class={'toggle ' + (c || '')}>
      <input
        disabled={disabled}
        checked={checked}
        type="checkbox"
        onChange={(e) => set(e.currentTarget.checked)}
      />
      <span>
        {label}
        {hint && <small>{hint}</small>}
      </span>
    </label>
  )
}
export function Tabs<T extends string>({
  choices,
  value,
  set,
  label,
  class: c,
}: Basic & { choices: Choices; value: T; set: (v: T) => void; label: string }) {
  return (
    <div class={'tabs ' + (c || '')} role="group" aria-label={label}>
      {items(choices).map(([v, name]) => (
        <button
          class={value === v ? 'active' : ''}
          key={v}
          type="button"
          aria-pressed={value === v}
          onClick={() => {
            if (value !== v) set(v as T)
          }}
        >
          {name}
        </button>
      ))}
    </div>
  )
}
export function Metrics({ items }: { items: [string, Child][] }) {
  return (
    <div class="metrics">
      {items.map(([t, v]) => (
        <div key={t}>
          <small>{t}</small>
          <strong>{typeof v === 'number' ? number(v) : v}</strong>
        </div>
      ))}
    </div>
  )
}
export function Table({ head, children, class: c }: Basic & { head: string[] }) {
  return (
    <div class={'table-wrap ' + (c || '')}>
      <table>
        <thead>
          <tr>
            {head.map((h, i) => (
              <th key={i}>{h}</th>
            ))}
          </tr>
        </thead>
        <tbody>{children}</tbody>
      </table>
    </div>
  )
}
export function Progress() {
  const p = ui.progress
  if (!p) return null
  return (
    <div class="veil">
      <div class="busy stack" role="dialog" aria-modal="true" aria-label={p.title}>
        <h2>{p.title}</h2>
        <p>{p.info.phase}</p>
        <progress max="100" value={p.info.percent || undefined} />
        {p.info.file && <small class="wrap">{p.info.file}</small>}
        {p.cancel && (
          <button class="minor" onClick={ui.cancel}>
            Zrušiť
          </button>
        )}
      </div>
    </div>
  )
}
export type Submit = JSX.GenericEventHandler<HTMLFormElement>
