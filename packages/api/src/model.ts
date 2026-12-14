// The shared vocabulary of the core and the UI, as JSON on the wire. Generated from crates/model by
// `cargo xtask codegen` (src/generated/); field names follow serde (snake_case), and keys the
// Rust side omits when empty are optional.

export type * from './generated/types';

/** The sync and RPC protocol version this build speaks. */
export const PROTOCOL = 1;
