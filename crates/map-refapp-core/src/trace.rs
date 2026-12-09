//! The recorded-trace cursor and dispatch cadence.
//!
//! The implementation lives in `rustic-maps-navigation::trace_replay` so the
//! contract's `TraceCursor` and `trace_dispatch_interval_milliseconds` and the
//! reference applications share one cursor and one cadence rule. This module
//! re-exports it for the existing refapp surface.

pub use rustic_maps_navigation::trace_replay::{
    MILLISECONDS_PER_SECOND, MINIMUM_TRACE_DISPATCH_INTERVAL_MILLISECONDS, TraceCursor,
    trace_dispatch_interval_milliseconds,
};
