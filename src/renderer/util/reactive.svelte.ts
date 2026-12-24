export interface ReadonlySignal<T> {
  readonly value: T;
}

export interface Signal<T> {
  value: T;
}

export function signal<T>(initial: T): Signal<T> {
  let current = $state.raw(initial);
  return {
    get value() {
      return current;
    },
    set value(next) {
      current = next;
    },
  };
}

export function computed<T>(read: () => T): ReadonlySignal<T> {
  const current = $derived.by(read);
  return {
    get value() {
      return current;
    },
  };
}

export function followForever(react: () => void): void {
  $effect.root(() => {
    $effect(react);
  });
}
