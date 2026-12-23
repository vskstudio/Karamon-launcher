export interface InvokeRoute<Input, Output> {
  readonly kind: 'invoke';
  readonly channel: string;
  readonly exchanges?: (input: Input) => Output;
}

export interface SendRoute {
  readonly kind: 'send';
  readonly channel: string;
}

export interface EventRoute<Payload> {
  readonly kind: 'event';
  readonly channel: string;
  readonly carries?: () => Payload;
}

export type AnyRoute = InvokeRoute<never, unknown> | SendRoute | EventRoute<unknown>;

interface InvokeRouteBuilder<Input> {
  takes: <Given>() => InvokeRouteBuilder<Given>;
  returns: <Output>() => InvokeRoute<Input, Output>;
}

export function invoke<Input = void>(channel: string): InvokeRouteBuilder<Input> {
  return { takes: () => invoke(channel), returns: () => ({ kind: 'invoke', channel }) };
}

export function send(channel: string): SendRoute {
  return { kind: 'send', channel };
}

export function event<Payload>(channel: string): EventRoute<Payload> {
  return { kind: 'event', channel };
}

type InvokeMethod<Input, Output> = [Input] extends [void] ? () => Promise<Output> : (input: Input) => Promise<Output>;

export type ApiMethod<R> =
  R extends InvokeRoute<infer Input, infer Output>
    ? InvokeMethod<Input, Output>
    : R extends SendRoute
      ? () => void
      : R extends EventRoute<infer Payload>
        ? (listener: (payload: Payload) => void) => void
        : never;

export type ApiOf<Routes> = { [Name in keyof Routes]: ApiMethod<Routes[Name]> };
