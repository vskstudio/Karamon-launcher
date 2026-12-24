<script lang="ts">
  import { cx } from '../cx';
  import Glyph from './Glyph.svelte';
  import './Controls.css';

  interface TextFieldProps {
    value: string;
    oninput: (value: string) => void;
    label: string;
    hideLabel?: boolean;
    placeholder?: string;
    type?: 'text' | 'search';
    hint?: string;
    error?: string | null;
    maxLength?: number;
    focusWhenOpened?: boolean;
    spellcheck?: boolean;
    element?: HTMLInputElement | null;
    onenter?: () => void;
    mono?: boolean;
    class?: string;
  }

  let {
    value,
    oninput,
    label,
    hideLabel = false,
    placeholder,
    type = 'text',
    hint,
    error,
    maxLength,
    focusWhenOpened = false,
    spellcheck = false,
    element = $bindable(null),
    onenter,
    mono = false,
    class: className,
  }: TextFieldProps = $props();
  const id = $props.id();
  const hintId = `${id}-hint`;
  const isSearch = $derived(type === 'search');
  const note = $derived(error ?? hint);

  function submitOnEnter(event: KeyboardEvent): void {
    if (event.key !== 'Enter' || !onenter) return;
    event.preventDefault();
    onenter();
  }
</script>

<div class={cx('ui-field', className)}>
  <label for={id} class={cx('ui-field__label', hideLabel && 'visually-hidden')}>{label}</label>
  <div class={cx('ui-field__box', isSearch && 'ui-field__box--search', error && 'is-invalid')}>
    {#if isSearch}<Glyph name="search" size={16} class="ui-field__icon" />{/if}
    <input
      bind:this={element}
      {id}
      class={cx('ui-field__input', mono && 'mono')}
      {type}
      {value}
      {placeholder}
      maxlength={maxLength}
      data-autofocus={focusWhenOpened ? '' : undefined}
      {spellcheck}
      autocomplete="off"
      aria-invalid={error ? true : undefined}
      aria-describedby={note ? hintId : undefined}
      oninput={(event) => oninput(event.currentTarget.value)}
      onkeydown={submitOnEnter}
    />
    {#if isSearch && value}
      <button type="button" class="ui-field__clear" aria-label="Effacer la recherche" onclick={() => oninput('')}>
        <Glyph name="close" size={14} />
      </button>
    {/if}
  </div>
  {#if note}
    <p id={hintId} class={cx('ui-field__hint', error && 'is-error')}>{note}</p>
  {/if}
</div>
