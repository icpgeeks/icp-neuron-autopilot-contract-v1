export type ExtractResponseOk<T> = T extends {Ok: infer O} ? O : never;
export type ExtractResponseError<T> = T extends {Err: infer E} ? E : never;
